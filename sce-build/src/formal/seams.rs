// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of a seams manifest, `sce-codegen formal seams` (docs/adr/0170, D6,
//! and the amendment of order step 3, items 1, 2 and 8 to 11): every
//! implementation of a seam the manifest names, proved against the seam's
//! contracts by the harness the generator writes of them.
//!
//! - COMPLETE: the rule of D5 admits the body, read in its crate as the Rust
//!   release Kani runs on expands it ([`super::seam_rule`]). A body it refuses
//!   is `formal/seam-harness-incomplete`, and no harness of it runs: a harness
//!   unwound to constant bounds would be no complete proof of it.
//! - INIT and STEP: the harness of the init, and that of each operation, each
//!   reported `VERIFICATION:- SUCCESSFUL` by the pinned Kani.
//! - COVERED: every cover of every harness satisfied, read by its status.
//! - SPECIFIED, of an implementation of a pure seam alone (one of no abstract
//!   state, no init and no world; docs/adr/0170, D4, and the amendment in
//!   order step 7): the body verified by the pinned Verus against the
//!   specification the generator writes of the seam's contracts
//!   ([`super::seam_verus`]). Its harness is obligation 2 alone.
//! - Each MUTANT, a change of the body that breaks what a user relies on, is
//!   refused: by the rule, by a harness that fails, or by a cover not
//!   satisfied; and a mutant of a pure seam's body the rule admits is refused
//!   by Verus too, so each of the two proofs is shown able to fail. A mutant
//!   whose text is not in the file once, or that does not build, shows
//!   nothing, and is refused as a declaration.
//!
//! Each implementation is judged in a copy of the work tree of its own (item
//! 1): every entry linked, the directories above the body's file made and the
//! body's file and the lock files written, so the harness is the child module
//! of the copy of the body's file and the tree is never written.
//!
//! An implementation whose every verdict held is kept in the discharge cache
//! under [`Discharger::Kani`] (item 10), and a later run whose every input is
//! the same reads it instead of running Kani; a pure seam's specification
//! that verified is kept under [`Discharger::Verus`] alike. A refused mutant
//! is a refutation, which the store never keeps, so every mutant is judged on
//! every run.
//!
//! An implementation names the limits its deployment builds it with (the
//! amendment for the first seam written above another, item 4): its seam is
//! read under them, they are among the inputs its verdict is kept under, so a
//! verdict reached at one number is never read for another, and the interface
//! its body compiles against must be the seam generated under them. That is
//! asked of the interface's `source-hash` (`forge::drift`), the digest of
//! the seam's input closure with the limits folded in that `generate` heads
//! the unit with: the unit is formatted where it is committed, so its text is
//! not the generator's, and whether a generated tree holds what the generator
//! writes of the inputs its header names is its tree's gate to judge. An
//! interface of another digest is the manifest not as the tree, a problem of
//! the declaration.
//!
//! `--list` writes every seam document the work tree holds and each
//! implementation the manifest names of it, with the checkers that judge it
//! (item 11, and the amendment in order step 7).
//!
//! Beside the bodies D5 refuses, the judge lists every premise no seam covers
//! in the statecharts the manifest names (the amendment of order step 6, item
//! 10): each `<sce:action>` of a statechart that imports no seam, each
//! host-run `<invoke>` of another type than `sce:seam`, and each seam a
//! statechart imports of which the manifest declares no implementation. A
//! premise is reported, not refused.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

use super::discharge::{self, Discharger, Key, KeyInputs, Record, Store};
use super::kani::{self, Kani};
use super::models::Report;
use super::seam_rule;
use super::seam_verus::{self, Verus};
use super::toolchain::{self, KaniPin};
use super::{FormalError, WorkDir};
use crate::forge::drift;
use crate::forge::generator::{HarnessTarget, VerusTarget, HARNESS_MODULE};
use crate::limits::{LimitError, Limits};

/// The surface's stability (docs/adr/0146, D5; `SCE_WIRE_CONTRACTS.md`), which the
/// header of `schemas/sce-formal-seams.v1.schema.json` repeats.
pub const SEAMS_SCHEMA_STATUS: &str = "pre-release";

const IMPLEMENTATION_KEYS: &[&str] = &[
    "seam",
    "lane",
    "crate",
    "type",
    "file",
    "interface",
    "mutants",
];
/// The keys an implementation may leave out: `limits`, whose absence is the
/// seam as written.
const OPTIONAL_KEYS: &[&str] = &["limits"];
/// The keys of an implementation that each name one thing by a text.
const NAMING_KEYS: &[&str] = &["seam", "lane", "crate", "type", "file", "interface"];
/// The keys a list line is written of, which hold no space.
const LISTED_KEYS: &[&str] = &["seam", "crate", "type"];
const MUTANT_KEYS: &[&str] = &["breaks", "from", "to"];

/// The lane whose implementations this judge proves.
pub const RUST: &str = "rust";
/// The lane of order step 4 of docs/adr/0170, refused by name until then.
const C11: &str = "c11";

/// The start tag of a seam document.
static SEAM_KIND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<scxml\b[^>]*\bsce:kind\s*=\s*"seam""#).expect("a valid expression")
});
static IDENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").expect("a valid expression"));

/// A seams manifest, as `schemas/sce-formal-seams.v1.schema.json` describes it.
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub v: Option<Value>,
    #[serde(default)]
    pub implementations: Vec<BTreeMap<String, Value>>,
    /// The statecharts the repository runs, each a path from the work tree's
    /// root, whose premises no seam covers the judge lists (docs/adr/0170, the
    /// amendment of order step 6, item 10).
    #[serde(default)]
    pub statecharts: Option<Value>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// One declared implementation, read from its entry once the declaration
/// holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Implementation {
    /// The seam document, from the work tree's root.
    pub seam: String,
    pub lane: String,
    /// The package's directory, from the work tree's root.
    pub krate: String,
    /// The implementing type as the body's module writes it.
    pub ty: String,
    /// The file of its body, from the work tree's root.
    pub file: String,
    /// The path of the module the seam's Rust unit is.
    pub interface: String,
    pub mutants: Vec<Mutant>,
    /// The numbers its deployment builds the seam's units with, by the name of
    /// each bound they move (the amendment for the first seam written above
    /// another, item 4); none for the seam as written.
    pub limits: Limits,
}

impl Implementation {
    /// What a report names it by: the limits beside the seam where it is built
    /// with any, so a verdict is never reported for another number.
    pub fn label(&self) -> String {
        if self.limits.is_empty() {
            format!("{} of {}", self.ty, self.seam)
        } else {
            format!(
                "{} of {} at {}",
                self.ty,
                self.seam,
                self.limits.words().join(" ")
            )
        }
    }
}

/// One change of a body that the judge must refuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    pub breaks: String,
    pub from: String,
    pub to: String,
}

/// How to judge a manifest's implementations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The megabytes of data Kani and each process it starts may use.
    pub megabytes: u64,
}

/// Read a manifest's text.
pub fn parse(text: &str) -> Result<Manifest, String> {
    serde_json::from_str(text).map_err(|e| format!("not a seams manifest: {e}"))
}

fn text_of(entry: &BTreeMap<String, Value>, key: &str) -> Option<String> {
    entry.get(key).and_then(Value::as_str).map(str::to_string)
}

/// The limits of an implementation's entry (the amendment for the first seam
/// written above another, item 4): its `limits`, a positive whole number that
/// fits 32 bits by each name, as `sce-codegen --limit name=N` takes one, and
/// none where it names none; or every reason it is no such object.
fn limits_of(entry: &BTreeMap<String, Value>) -> Result<Limits, Vec<String>> {
    let Some(given) = entry.get("limits") else {
        return Ok(Limits::none());
    };
    let Some(given) = given.as_object() else {
        return Err(vec![format!(
            "limits is {given}, and what it holds is the number of each bound it moves, by its name"
        )]);
    };
    let mut limits = Limits::none();
    let mut problems = Vec::new();
    for (name, value) in given {
        let taken = value
            .as_u64()
            .and_then(|number| u32::try_from(number).ok())
            .filter(|number| *number > 0)
            .ok_or_else(|| LimitError::BadNumber {
                name: name.clone(),
                value: value.to_string(),
            })
            .and_then(|number| std::mem::take(&mut limits).with(name, number));
        match taken {
            Ok(more) => limits = more,
            Err(refused) => problems.push(refused.to_string()),
        }
    }
    if problems.is_empty() {
        Ok(limits)
    } else {
        Err(problems)
    }
}

/// The file of the module `module` of the library of the crate at `krate`, a
/// path from the crate's root with `crate` left out, from the work tree's root:
/// `<krate>/src/a/b.rs` or `<krate>/src/a/b/mod.rs`, the files
/// [`module_path()`] reads as `a::b`; or why there is none.
pub fn interface_file(root: &Path, krate: &str, module: &[String]) -> Result<String, String> {
    let base = format!("{krate}/src/{}", module.join("/"));
    let candidates = [format!("{base}.rs"), format!("{base}/mod.rs")];
    candidates
        .iter()
        .find(|file| root.join(file).is_file())
        .cloned()
        .ok_or_else(|| {
            format!(
                "crate::{}: neither {} nor {} is there, so no interface is found for the body to compile against",
                module.join("::"),
                candidates[0],
                candidates[1]
            )
        })
}

/// The `source-hash` `generate` heads the units of the seam at `seam` with
/// under `limits`: the digest of its input closure, with the limits folded in
/// ([`drift::InputClosure`]).
fn generated_digest(root: &Path, seam: &str, limits: &Limits) -> Result<String, String> {
    let _limits = crate::limits::scope(limits);
    let path = root.join(seam);
    drift::InputClosure::of(&[path.as_path()], drift::ClosureOptions::default())
        .map(|closure| drift::DriftHeader::of(&closure).source_hex())
        .map_err(|e| format!("{seam}: its input closure cannot be read: {e}"))
}

/// How the limits an implementation names are spelled in a refusal.
fn spelled(limits: &Limits) -> String {
    if limits.is_empty() {
        "with no limit".to_string()
    } else {
        format!("at {}", limits.words().join(" "))
    }
}

/// Why the interface at `module` of the crate at `krate` is not the seam at
/// `seam` generated under `limits`, or None where it is: its header states
/// the digest `generate` heads the seam's unit with under them (the amendment
/// for the first seam written above another, item 4).
fn interface_problem(
    root: &Path,
    seam: &str,
    krate: &str,
    module: &[String],
    limits: &Limits,
) -> Option<String> {
    let file = match interface_file(root, krate, module) {
        Ok(file) => file,
        Err(problem) => return Some(problem),
    };
    let Ok(text) = std::fs::read_to_string(root.join(&file)) else {
        return Some(format!("{file}: cannot be read"));
    };
    let Some(header) = drift::parse_embedded_header(&text) else {
        return Some(format!(
            "{file} carries no SCE-GENERATED header, so nothing says the interface the body compiles against was generated from {seam}"
        ));
    };
    let expected = match generated_digest(root, seam, limits) {
        Ok(expected) => expected,
        Err(problem) => return Some(problem),
    };
    let at = spelled(limits);
    (header.source_hash_hex != expected).then(|| {
        format!(
            "{file} is not {seam} generated {at}: its source-hash is {}, and {seam} generated {at} is headed {expected}, so the manifest is not as the tree; declare the limits the interface was generated at, or generate it {at}",
            header.source_hash_hex
        )
    })
}

/// The path of the module `file` is of the library of the crate at `krate`,
/// from the crate's root: `src/lib.rs` is the root, and `src/a/b.rs` and
/// `src/a/b/mod.rs` are `a::b`. None for a file that is no module of the
/// library: one outside `src`, no Rust file, `src/main.rs` or one under
/// `src/bin`.
pub fn module_path(krate: &str, file: &str) -> Option<Vec<String>> {
    let relative = Path::new(file)
        .strip_prefix(Path::new(krate).join("src"))
        .ok()?;
    if relative.extension().and_then(|ext| ext.to_str()) != Some("rs") {
        return None;
    }
    let mut parts = relative
        .with_extension("")
        .components()
        .map(|part| match part {
            Component::Normal(part) => part.to_str().map(str::to_string),
            _ => None,
        })
        .collect::<Option<Vec<String>>>()?;
    match parts.as_slice() {
        [only] if only == "lib" => return Some(Vec::new()),
        [only] if only == "main" => return None,
        [first, ..] if first == "bin" => return None,
        _ => {}
    }
    if parts.last().is_some_and(|last| last == "mod") {
        parts.pop();
    }
    (!parts.is_empty() && parts.iter().all(|part| IDENT.is_match(part))).then_some(parts)
}

/// What the manifest and the files it names get wrong, with no Kani.
pub fn declared(manifest: &Manifest, root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    if manifest.v != Some(Value::from(1)) {
        let given = manifest
            .v
            .as_ref()
            .map_or("none".to_string(), Value::to_string);
        problems.push(format!(
            "the manifest is of version {given}, and this judge reads version 1 (\"v\": 1)"
        ));
    }
    for key in manifest.other.keys() {
        problems.push(format!(
            "the manifest names {key:?}, which it does not declare: a tool is pinned by the judge (docs/adr/0146, D3)"
        ));
    }
    match &manifest.statecharts {
        None => {}
        Some(Value::Array(paths)) => {
            let mut charts: BTreeSet<&str> = BTreeSet::new();
            for path in paths {
                let Some(chart) = path
                    .as_str()
                    .filter(|chart| !chart.is_empty() && !chart.contains(char::is_whitespace))
                else {
                    problems.push(format!(
                        "the statechart {path} is no path: a text of at least one character, with no space"
                    ));
                    continue;
                };
                if !charts.insert(chart) {
                    problems.push(format!("the statechart {chart} is named twice"));
                }
                match std::fs::read_to_string(root.join(chart)) {
                    Err(_) => problems.push(format!("the statechart {chart}: no such file")),
                    Ok(text) if SEAM_KIND.is_match(&text) => problems.push(format!(
                        "the statechart {chart} is a seam document, which an implementation names"
                    )),
                    Ok(_) => {}
                }
            }
        }
        Some(other) => problems.push(format!(
            "the manifest's statecharts is {other}, and what it names is a list of paths from the work tree's root"
        )),
    }
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for entry in &manifest.implementations {
        let ty = text_of(entry, "type").unwrap_or_default();
        let seam = text_of(entry, "seam").unwrap_or_default();
        let name = format!("{} of {}", or_unknown(&ty), or_unknown(&seam));
        for key in IMPLEMENTATION_KEYS {
            if !entry.contains_key(*key) {
                problems.push(format!("{name}: missing key {key}"));
            }
        }
        for key in entry.keys() {
            if !IMPLEMENTATION_KEYS.contains(&key.as_str())
                && !OPTIONAL_KEYS.contains(&key.as_str())
            {
                problems.push(format!("{name}: unknown key {key}"));
            }
        }
        let limits = match limits_of(entry) {
            Ok(limits) => Some(limits),
            Err(found) => {
                problems.extend(
                    found
                        .into_iter()
                        .map(|problem| format!("{name}: {problem}")),
                );
                None
            }
        };
        for key in NAMING_KEYS {
            if entry
                .get(*key)
                .is_some_and(|given| given.as_str().is_none_or(str::is_empty))
            {
                problems.push(format!("{name}: {key} is a text of at least one character"));
            }
        }
        for key in LISTED_KEYS {
            if text_of(entry, key).is_some_and(|given| given.contains(char::is_whitespace)) {
                problems.push(format!(
                    "{name}: {key} holds a space, which the lines of --list are split at"
                ));
            }
        }
        let lane = text_of(entry, "lane").unwrap_or_default();
        if lane == C11 {
            problems.push(format!(
                "{name}: the lane c11 is judged from order step 4 of docs/adr/0170 on, and a declaration of it is refused until then"
            ));
        } else if !lane.is_empty() && lane != RUST {
            problems.push(format!(
                "{name}: {lane:?} is no lane an implementation of a seam is judged in"
            ));
        }
        let mut seam_held = false;
        if !seam.is_empty() {
            match std::fs::read_to_string(root.join(&seam)) {
                Err(_) => problems.push(format!("{name}: {seam}: no such file")),
                Ok(text) if !SEAM_KIND.is_match(&text) => problems.push(format!(
                    "{name}: {seam} is no seam document (sce:kind=\"seam\")"
                )),
                Ok(_) => seam_held = true,
            }
        }
        let krate = text_of(entry, "crate").unwrap_or_default();
        let crate_held = !krate.is_empty() && root.join(&krate).join("Cargo.toml").is_file();
        if !krate.is_empty() && !crate_held {
            problems.push(format!("{name}: {krate} holds no Cargo.toml"));
        }
        let file = text_of(entry, "file").unwrap_or_default();
        let mut body = None;
        if !file.is_empty() && !krate.is_empty() {
            if module_path(&krate, &file).is_none() {
                problems.push(format!(
                    "{name}: {file} is no module of the library of {krate}: a Rust file under {krate}/src, but its main.rs and its bin"
                ));
            } else {
                match std::fs::read_to_string(root.join(&file)) {
                    Ok(text) => body = Some(text),
                    Err(_) => problems.push(format!("{name}: {file}: no such file")),
                }
            }
        }
        let interface = text_of(entry, "interface").unwrap_or_default();
        let mut module = None;
        if !interface.is_empty() {
            let segments: Vec<&str> = interface.split("::").collect();
            if segments.len() < 2 || !segments.iter().all(|segment| IDENT.is_match(segment)) {
                problems.push(format!(
                    "{name}: {interface} is no path of a module: two segments or more, each a name"
                ));
            } else if segments[0] != "crate" {
                problems.push(format!(
                    "{name}: {interface} does not start at the root of the body's crate, crate::, so the file of the interface the body compiles against is not found"
                ));
            } else {
                module = Some(
                    segments[1..]
                        .iter()
                        .map(|segment| segment.to_string())
                        .collect::<Vec<String>>(),
                );
            }
        }
        if let (true, true, Some(module), Some(limits)) = (seam_held, crate_held, &module, &limits)
        {
            problems.extend(
                interface_problem(root, &seam, &krate, module, limits)
                    .map(|problem| format!("{name}: {problem}")),
            );
        }
        if !file.is_empty() && !ty.is_empty() && !seen.insert((file.clone(), ty.clone())) {
            problems.push(format!("{name}: {file} is declared twice of it"));
        }
        let mutants = entry
            .get("mutants")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if mutants.is_empty() {
            problems.push(format!(
                "{name}: no mutant, so nothing shows that its proof can fail"
            ));
        }
        for mutant in &mutants {
            let mut keys: Vec<String> = mutant
                .as_object()
                .map(|o| o.keys().cloned().collect())
                .unwrap_or_default();
            keys.sort();
            let whole = keys.len() == MUTANT_KEYS.len()
                && MUTANT_KEYS.iter().all(|key| {
                    keys.iter().any(|k| k == key) && mutant.get(*key).is_some_and(Value::is_string)
                });
            if !whole {
                problems.push(format!("{name}: a mutant has the keys {keys:?}"));
                continue;
            }
            let field = |key: &str| mutant[key].as_str().unwrap_or("").to_string();
            let (breaks, from, to) = (field("breaks"), field("from"), field("to"));
            if breaks.is_empty() {
                problems.push(format!("{name}: a mutant does not say what it breaks"));
            }
            if let Some(text) = &body {
                let times = text.matches(from.as_str()).count();
                if from.is_empty() || times != 1 {
                    problems.push(format!(
                        "{name}: mutant \"{breaks}\": its text is there {times} times"
                    ));
                }
            }
            if from == to {
                problems.push(format!("{name}: mutant \"{breaks}\": changes nothing"));
            }
        }
    }
    problems
}

fn or_unknown(text: &str) -> &str {
    if text.is_empty() {
        "?"
    } else {
        text
    }
}

fn implementations_of(manifest: &Manifest) -> Vec<Implementation> {
    manifest
        .implementations
        .iter()
        .map(|entry| Implementation {
            seam: text_of(entry, "seam").unwrap_or_default(),
            lane: text_of(entry, "lane").unwrap_or_default(),
            krate: text_of(entry, "crate").unwrap_or_default(),
            ty: text_of(entry, "type").unwrap_or_default(),
            file: text_of(entry, "file").unwrap_or_default(),
            interface: text_of(entry, "interface").unwrap_or_default(),
            limits: limits_of(entry).unwrap_or_default(),
            mutants: entry
                .get("mutants")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|m| Mutant {
                    breaks: m["breaks"].as_str().unwrap_or("").to_string(),
                    from: m["from"].as_str().unwrap_or("").to_string(),
                    to: m["to"].as_str().unwrap_or("").to_string(),
                })
                .collect(),
        })
        .collect()
}

/// The statecharts `manifest` names, once its declaration holds.
fn statecharts_of(manifest: &Manifest) -> Vec<String> {
    manifest
        .statecharts
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// `path`, a path from the work tree's root, with each `.` dropped and each
/// `..` taking the name before it, its names joined by `/`: two spellings of
/// one file of the tree are one.
fn lexical(path: &Path) -> String {
    let mut names: Vec<String> = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => names.push(name.to_string_lossy().into_owned()),
            Component::ParentDir => {
                names.pop();
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    names.join("/")
}

/// The premises no seam covers in the statecharts `statecharts` name, each
/// read from the work tree at `root` as a build reads it (docs/adr/0170, the
/// amendment of order step 6, item 10), in the order the statecharts are
/// named. A statechart that cannot be read is a problem of the declaration,
/// and every one is answered at once.
pub fn unjudged_premises(
    root: &Path,
    statecharts: &[String],
    implementations: &[Implementation],
) -> Result<Vec<String>, Vec<String>> {
    let implemented: BTreeSet<String> = implementations
        .iter()
        .map(|implementation| lexical(Path::new(&implementation.seam)))
        .collect();
    let mut premises = Vec::new();
    let mut problems = Vec::new();
    for chart in statecharts {
        let path = root.join(chart);
        match crate::parser::SCXMLParser::new().parse_file(&path.to_string_lossy()) {
            Ok(model) => premises.extend(premises_of(chart, &model, &implemented)),
            Err(err) => problems.push(format!("the statechart {chart} cannot be read: {err}")),
        }
    }
    if problems.is_empty() {
        Ok(premises)
    } else {
        Err(problems)
    }
}

/// The premises no seam covers in `model`, the statechart at `chart`, sorted:
/// each `<sce:action>` of a statechart that imports no seam, an operation of
/// its host's own (one that imports a seam calls every action through one);
/// each host-run `<invoke>` of another type than `sce:seam`; and each seam it
/// imports whose document `implemented` does not hold.
fn premises_of(
    chart: &str,
    model: &crate::model::SCXMLModel,
    implemented: &BTreeSet<String>,
) -> Vec<String> {
    let mut found: BTreeSet<String> = BTreeSet::new();
    if model.imported_seams.is_empty() {
        crate::host_processor_analyzer::walk_model_actions(model, &mut |state, action| {
            if action.action_type == "native_action" {
                found.insert(format!(
                    "{chart}: <sce:action name=\"{}\"> in the state {state}: a host operation no seam covers",
                    action.native_action_name
                ));
            }
        });
    }
    for (state, held) in &model.states {
        for invoke in &held.invokes {
            if let crate::model::Invoke::Unsupported(info) = invoke {
                if info.invoke_type != crate::forge::seam_call::SEAM_INVOKE_TYPE {
                    found.insert(format!(
                        "{chart}: <invoke type=\"{}\" id=\"{}\"> in the state {state}: a host-run invocation no seam covers",
                        info.invoke_type, info.base.invoke_id
                    ));
                }
            }
        }
    }
    let beside = Path::new(chart).parent().unwrap_or_else(|| Path::new(""));
    for import in model
        .forge_imports
        .iter()
        .filter(|import| import.kind == crate::forge::model::ForgeKind::Seam)
    {
        let seam = lexical(&beside.join(&import.src));
        if !implemented.contains(&seam) {
            found.insert(format!(
                "{chart}: the seam {seam}, imported as {}: no implementation of it is declared",
                import.alias
            ));
        }
    }
    found.into_iter().collect()
}

/// The manifest at `manifest_path`, read and held to its declaration, and
/// the root of the work tree its paths are read from.
fn read_manifest(manifest_path: &Path) -> Result<(Manifest, PathBuf), FormalError> {
    let shown = manifest_path.display().to_string();
    let text = std::fs::read_to_string(manifest_path).map_err(|e| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![format!("cannot be read: {e}")],
    })?;
    let manifest = parse(&text).map_err(|problem| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![problem],
    })?;
    let root = super::work_tree_root(manifest_path, "a seams manifest")?;
    Ok((manifest, root))
}

/// The checkers that judge an implementation of a seam, as `--list` names
/// them: Kani, and Verus beside it where the seam is pure (the amendment in
/// order step 7).
pub fn checkers(pure: bool) -> &'static str {
    if pure {
        "kani,verus"
    } else {
        "kani"
    }
}

/// The lines of `--list` (the amendment of order step 3, item 11, and the
/// amendment in order step 7): each implementation of each document,
/// `<document> <lane> <crate> <type> <checkers>`, its checkers those of
/// [`checkers`] by whether its document is among `pure`, and a document no
/// implementation names alone on its line.
pub fn listing(
    documents: &BTreeSet<String>,
    implementations: &[Implementation],
    pure: &BTreeSet<String>,
) -> Vec<String> {
    documents
        .iter()
        .flat_map(|document| {
            let named: Vec<String> = implementations
                .iter()
                .filter(|implementation| &implementation.seam == document)
                .map(|implementation| {
                    format!(
                        "{document} {} {} {} {}",
                        implementation.lane,
                        implementation.krate,
                        implementation.ty,
                        checkers(pure.contains(document))
                    )
                })
                .collect();
            if named.is_empty() {
                vec![document.clone()]
            } else {
                named
            }
        })
        .collect()
}

/// Every seam document of the work tree at `root`: each file Git tracks, or
/// would track, whose start tag names the seam kind.
pub fn seam_documents(root: &Path) -> Result<BTreeSet<String>, FormalError> {
    let ran = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            "*.scxml",
        ])
        .output()
        .map_err(|e| FormalError::ToolUnavailable {
            tool: "git".to_string(),
            detail: format!("cannot run git ls-files in {}: {e}", root.display()),
        })?;
    if !ran.status.success() {
        return Err(FormalError::ToolUnavailable {
            tool: "git".to_string(),
            detail: format!(
                "git ls-files: {}",
                String::from_utf8_lossy(&ran.stderr).trim()
            ),
        });
    }
    Ok(String::from_utf8_lossy(&ran.stdout)
        .split('\0')
        .filter(|path| !path.is_empty())
        .filter(|path| {
            std::fs::read_to_string(root.join(path)).is_ok_and(|text| SEAM_KIND.is_match(&text))
        })
        .map(str::to_string)
        .collect())
}

/// The list of `--list` of the manifest at `manifest_path`, once its
/// declaration holds.
pub fn list(manifest_path: &Path) -> Result<Vec<String>, FormalError> {
    let (manifest, root) = read_manifest(manifest_path)?;
    let problems = declared(&manifest, &root);
    if !problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: manifest_path.display().to_string(),
            problems,
        });
    }
    let implementations = implementations_of(&manifest);
    let mut pure = BTreeSet::new();
    let mut problems = Vec::new();
    for implementation in &implementations {
        match is_pure(&root, implementation) {
            Ok(true) => {
                pure.insert(implementation.seam.clone());
            }
            Ok(false) => {}
            Err(problem) => problems.push(problem),
        }
    }
    if !problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: manifest_path.display().to_string(),
            problems,
        });
    }
    let mut documents = seam_documents(&root)?;
    documents.extend(implementations.iter().map(|i| i.seam.clone()));
    Ok(listing(&documents, &implementations, &pure))
}

/// Whether the seam of `implementation` is pure (the amendment in order step
/// 7), read under the limits it is built with; or why it cannot be read.
fn is_pure(root: &Path, implementation: &Implementation) -> Result<bool, String> {
    let _limits = crate::limits::scope(&implementation.limits);
    seam_of(root, implementation).map(|reading| reading.pure)
}

/// The reading of the seam of `implementation`, under the limits the caller
/// holds; or why it cannot be read.
fn seam_of(root: &Path, implementation: &Implementation) -> Result<crate::SeamReading, String> {
    let label = implementation.label();
    match crate::seam_reading_file(
        &root.join(&implementation.seam),
        &[],
        &crate::ForgeCompileOptions::default(),
    ) {
        Ok(Some(reading)) => Ok(reading),
        Ok(None) => Err(format!("{label}: {} is no seam", implementation.seam)),
        Err(err) => Err(format!("{label}: {}: {err}", implementation.seam)),
    }
}

/// Lay the work tree at `root` out in `into` for the body at `file` (the
/// amendment of order step 3, item 1): each entry linked, but the directories
/// above the body's file, which are made, and the body's file and each lock
/// file of those directories, which are copied, since cargo writes a lock file
/// and the work tree is never written. The work tree's `.git` and `target` are
/// left out.
pub fn stage(root: &Path, into: &Path, file: &str) -> std::io::Result<()> {
    let above: Vec<PathBuf> = Path::new(file)
        .ancestors()
        .skip(1)
        .map(Path::to_path_buf)
        .collect();
    for dir in &above {
        let made = into.join(dir);
        std::fs::create_dir_all(&made)?;
        for entry in std::fs::read_dir(root.join(dir))? {
            let name = entry?.file_name();
            let relative = dir.join(&name);
            let at_root = dir.as_os_str().is_empty();
            if at_root && (name == ".git" || name == "target") {
                continue;
            }
            if above.contains(&relative) {
                continue;
            }
            if relative == Path::new(file) || name == "Cargo.lock" {
                std::fs::copy(root.join(&relative), made.join(&name))?;
                continue;
            }
            link(&root.join(&relative), &made.join(&name))?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link(original: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

#[cfg(windows)]
fn link(original: &Path, link: &Path) -> std::io::Result<()> {
    if original.is_dir() {
        std::os::windows::fs::symlink_dir(original, link)
    } else {
        std::os::windows::fs::symlink_file(original, link)
    }
}

/// The line appended to the copy of the body's file (item 1).
fn harness_line(harness: &Path) -> String {
    format!(
        "\n#[cfg(kani)]\n#[path = {:?}]\nmod {HARNESS_MODULE};\n",
        harness.display().to_string()
    )
}

/// The harnesses of a seam whose Rust unit `names` spells, each by its function
/// and by what its verdict names it: the init's, then each operation's.
fn harnesses_of(names: &crate::forge::generator::SeamRustNames) -> Vec<(String, String)> {
    names
        .operations
        .iter()
        .map(|operation| {
            if operation == "init" {
                ("init".to_string(), "init".to_string())
            } else {
                (
                    format!("operation_{operation}"),
                    format!("step {operation}"),
                )
            }
        })
        .collect()
}

/// Each verdict of one run of the harnesses (the amendment of order step 3,
/// item 9), in order: what it names (`init`, `step <op>`, `covered`), and
/// why it did not hold, or None.
pub fn verdicts(
    reading: &kani::Reading,
    harnesses: &[(String, String)],
) -> Vec<(String, Option<String>)> {
    let mut verdicts = Vec::new();
    let mut uncovered = Vec::new();
    for (function, what) in harnesses {
        let harness = reading.harness(&format!("{HARNESS_MODULE}::{function}"));
        let why = match harness {
            None => Some("Kani checked no harness of it".to_string()),
            Some(harness) => match harness.verified {
                Some(true) => None,
                Some(false) if harness.failed.is_empty() => Some("refused".to_string()),
                Some(false) => Some(format!("refused: {}", harness.failed.join("; "))),
                None => Some("Kani printed no verdict of it".to_string()),
            },
        };
        verdicts.push((what.clone(), why));
        match harness {
            Some(harness) if harness.covered() => {}
            Some(harness) if !harness.unsatisfied.is_empty() => {
                uncovered.push(format!("{function}: {}", harness.unsatisfied.join(", ")))
            }
            Some(harness) => uncovered.push(format!(
                "{function}: {} of {} covers satisfied",
                harness.covers.map_or(0, |(satisfied, _)| satisfied),
                harness.covers.map_or(0, |(_, held)| held)
            )),
            None => uncovered.push(format!("{function}: not run")),
        }
    }
    verdicts.push((
        "covered".to_string(),
        (!uncovered.is_empty()).then(|| format!("not satisfied: {}", uncovered.join("; "))),
    ));
    verdicts
}

/// What became of the implementations judged so far.
#[derive(Debug, Default)]
struct Outcome {
    /// What the declaration gets wrong that only a run finds: a mutant that
    /// does not build, a seam that cannot be read.
    declaration: Vec<String>,
    /// The rule's refusals.
    incomplete: Vec<String>,
    /// The verdicts not as declared.
    failures: Vec<String>,
    runs: usize,
}

impl Outcome {
    /// Refuse the declaration for `problem`, found by a run.
    fn refuse(&mut self, report: &mut Report<'_>, problem: String) {
        (report.out)(&format!("FAIL {problem}"));
        self.declaration.push(problem);
    }
}

/// One implementation's copy of the work tree, and where its runs are kept.
struct Staged {
    _dir: WorkDir,
    tree: PathBuf,
    crate_dir: PathBuf,
    body: PathBuf,
    harness: PathBuf,
    target: PathBuf,
}

/// Why no Verus specification of a body of a pure seam was written.
enum Unwritten {
    /// An operation of the body is no function of its arguments, one line
    /// per refusal: the body's to answer.
    Body(Vec<String>),
    /// The seam's specification cannot be written: the declaration's.
    Seam(String),
}

/// One run of Verus on a specification.
struct VerusRun {
    /// The lines of the specification that would make Verus take something
    /// on trust; Verus is not run where there is one.
    trusted: Vec<String>,
    status: i32,
    output: String,
    /// Where its output is kept.
    log: PathBuf,
}

/// What became of a mutant of a pure seam's body under Verus.
enum MutantSpecified {
    /// Refused, by what.
    Refused(String),
    /// Not refused, and why.
    Held(String),
    /// No specification of it can be written, a problem of the declaration.
    Unwritten(String),
}

/// What the rule read of one text of the body.
enum Read {
    /// The crate did not expand; what cargo and the compiler said.
    Unexpanded(String),
    /// The rule refused the body, one line per refusal.
    Refused(Vec<String>),
    /// The rule admitted the body; its harness, or why none could be written.
    Admitted(Result<String, String>),
}

/// The judge of one manifest's implementations.
struct Judge<'a> {
    root: &'a Path,
    kani: &'a Kani,
    pin: &'a KaniPin,
    /// The pinned Verus, admitted where an implementation of a pure seam is
    /// declared (the amendment in order step 7).
    verus: Option<&'a Verus>,
    store: Option<&'a Store>,
    logs: &'a Path,
    /// Where each specification Verus verifies and its output are kept.
    verus_logs: &'a Path,
}

impl Judge<'_> {
    /// Stage the work tree for `implementation`.
    fn staged(&self, implementation: &Implementation) -> Result<Staged, FormalError> {
        let dir = WorkDir::new("kani-seam")?;
        let tree = dir.path().join("tree");
        stage(self.root, &tree, &implementation.file).map_err(|e| {
            FormalError::ToolUnavailable {
                tool: "a working directory".to_string(),
                detail: format!(
                    "cannot lay the work tree out for {} in {}: {e}",
                    implementation.file,
                    tree.display()
                ),
            }
        })?;
        Ok(Staged {
            crate_dir: tree.join(&implementation.krate),
            body: tree.join(&implementation.file),
            harness: dir.path().join(format!("{HARNESS_MODULE}.rs")),
            target: dir.path().join("target"),
            tree,
            _dir: dir,
        })
    }

    /// Write `text` as the body's file, expand the crate and read the body
    /// against the rule; where it admits the body, write its harness.
    fn read(
        &self,
        staged: &Staged,
        implementation: &Implementation,
        reading: &crate::SeamReading,
        text: &str,
    ) -> Result<(Read, String), FormalError> {
        let written = format!("{text}{}", harness_line(&staged.harness));
        std::fs::write(&staged.body, written).map_err(|e| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!("cannot write {}: {e}", staged.body.display()),
        })?;
        let expansion = self.kani.expand(&staged.crate_dir, &staged.target)?;
        let Some(expanded) = expansion.expanded else {
            return Ok((
                Read::Unexpanded(expansion.messages.clone()),
                expansion.messages,
            ));
        };
        let module = module_path(&implementation.krate, &implementation.file).unwrap_or_default();
        let body = seam_rule::Body {
            file: &implementation.file,
            module: &module,
            type_spelling: &implementation.ty,
        };
        let admitted = match seam_rule::judge(&expanded, text, &body, &reading.names) {
            Err(refusals) => return Ok((Read::Refused(refusals), expansion.messages)),
            Ok(admitted) => admitted,
        };
        let target = HarnessTarget {
            interface: implementation.interface.clone(),
            body: implementation.ty.clone(),
            fields: admitted.fields,
            body_loop_bound: admitted.loop_bound,
        };
        let harness = match crate::seam_harness_file(
            &self.root.join(&implementation.seam),
            &[],
            &crate::ForgeCompileOptions::default(),
            &target,
        ) {
            Ok(Some(harness)) => harness,
            Ok(None) => {
                return Ok((
                    Read::Admitted(Err(format!("{} is no seam", implementation.seam))),
                    expansion.messages,
                ))
            }
            Err(err) => return Ok((Read::Admitted(Err(err.to_string())), expansion.messages)),
        };
        std::fs::write(&staged.harness, &harness).map_err(|e| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!("cannot write {}: {e}", staged.harness.display()),
        })?;
        Ok((Read::Admitted(Ok(harness)), expansion.messages))
    }

    /// Keep `output` whole for the `run`th run of `implementation` (0 for
    /// the body as it stands, `n` for its `n`th mutant), and answer where.
    fn keep(
        &self,
        implementation: &Implementation,
        run: usize,
        output: &str,
    ) -> Result<PathBuf, FormalError> {
        let name: String = implementation
            .ty
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let kept = match run {
            0 => self
                .logs
                .join(format!("{}.{name}.log", implementation.file)),
            n => self
                .logs
                .join(format!("{}.{name}-{n}.log", implementation.file)),
        };
        super::proofs::keep(&kept, output).map_err(|e| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!("cannot keep the output of Kani in {}: {e}", kept.display()),
        })?;
        Ok(kept)
    }

    /// What a discharge of `implementation` is a function of in the work tree:
    /// every file of the packages its crate is built from, by its path from the
    /// root, and the lock file of its workspace. None where a package it is
    /// built from lies outside the work tree, which no key covers.
    fn built_from(&self, staged: &Staged) -> Result<Option<BuiltFrom>, FormalError> {
        let metadata = self.kani.metadata(&staged.crate_dir, &staged.target)?;
        let Some(dirs) = local_packages(&metadata, &staged.crate_dir, &staged.tree) else {
            return Ok(None);
        };
        let mut args: Vec<String> = [
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
        ]
        .iter()
        .map(|arg| arg.to_string())
        .collect();
        args.extend(dirs.iter().map(|dir| {
            if dir.as_os_str().is_empty() {
                ".".to_string()
            } else {
                dir.to_string_lossy().into_owned()
            }
        }));
        let ran = Command::new("git")
            .arg("-C")
            .arg(self.root)
            .args(&args)
            .output()
            .map_err(|e| FormalError::ToolUnavailable {
                tool: "git".to_string(),
                detail: format!("cannot run git ls-files in {}: {e}", self.root.display()),
            })?;
        if !ran.status.success() {
            return Err(FormalError::ToolUnavailable {
                tool: "git".to_string(),
                detail: format!(
                    "git ls-files: {}",
                    String::from_utf8_lossy(&ran.stderr).trim()
                ),
            });
        }
        let paths: BTreeSet<String> = String::from_utf8_lossy(&ran.stdout)
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_string)
            .collect();
        let files = paths
            .into_iter()
            .map(|path| {
                let bytes = std::fs::read(self.root.join(&path)).unwrap_or_default();
                (path, bytes)
            })
            .collect();
        let lock = metadata
            .get("workspace_root")
            .and_then(Value::as_str)
            .and_then(|workspace| std::fs::read(Path::new(workspace).join("Cargo.lock")).ok())
            .unwrap_or_default();
        Ok(Some(BuiltFrom { files, lock }))
    }

    /// The Verus specification of `text`, a text of the body's file of
    /// `implementation`, as the generator writes it of the seam (the
    /// amendment in order step 7); or why none is written.
    fn specification(
        &self,
        implementation: &Implementation,
        reading: &crate::SeamReading,
        text: &str,
    ) -> Result<String, Unwritten> {
        let module = module_path(&implementation.krate, &implementation.file).unwrap_or_default();
        let body = seam_rule::Body {
            file: &implementation.file,
            module: &module,
            type_spelling: &implementation.ty,
        };
        let operations =
            seam_verus::operations(text, &body, &reading.names).map_err(Unwritten::Body)?;
        let target = VerusTarget {
            body: implementation.ty.clone(),
            operations,
        };
        match crate::seam_verus_file(
            &self.root.join(&implementation.seam),
            &[],
            &crate::ForgeCompileOptions::default(),
            &target,
        ) {
            Ok(Some(specification)) => Ok(specification),
            Ok(None) => Err(Unwritten::Seam(format!(
                "{} is no seam",
                implementation.seam
            ))),
            Err(err) => Err(Unwritten::Seam(err.to_string())),
        }
    }

    /// The pinned Verus, which an implementation of a pure seam needs.
    fn verus(&self, implementation: &Implementation) -> Result<&Verus, FormalError> {
        self.verus.ok_or_else(|| FormalError::ToolUnavailable {
            tool: "Verus".to_string(),
            detail: format!(
                "{} is of a pure seam, whose specification Verus verifies, and no Verus was admitted",
                implementation.label()
            ),
        })
    }

    /// Run Verus on `specification` for the `run`th run of `implementation`
    /// (0 for the body as it stands, `n` for its `n`th mutant), the
    /// specification and Verus's output kept whole; Verus is not run of a
    /// specification that would take something on trust.
    fn run_verus(
        &self,
        implementation: &Implementation,
        run: usize,
        specification: &str,
    ) -> Result<VerusRun, FormalError> {
        let verus = self.verus(implementation)?;
        let (kept_specification, log) =
            seam_verus::kept_paths(self.verus_logs, implementation, run);
        let unkept = |path: &Path, e: std::io::Error| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!("cannot keep {}: {e}", path.display()),
        };
        super::proofs::keep(&kept_specification, specification)
            .map_err(|e| unkept(&kept_specification, e))?;
        let trusted = seam_verus::taken_on_trust(specification);
        if !trusted.is_empty() {
            return Ok(VerusRun {
                trusted,
                status: -1,
                output: String::new(),
                log,
            });
        }
        let (status, output) = seam_verus::verify(verus, specification)?;
        super::proofs::keep(&log, &output).map_err(|e| unkept(&log, e))?;
        Ok(VerusRun {
            trusted,
            status,
            output,
            log,
        })
    }

    /// The verdict `specified` of the body of `implementation` as it stands,
    /// `source`: its Verus specification verified, or read from the
    /// discharge cache where it was kept (the amendment in order step 7).
    fn specify(
        &self,
        implementation: &Implementation,
        reading: &crate::SeamReading,
        source: &str,
        outcome: &mut Outcome,
        report: &mut Report<'_>,
    ) -> Result<(), FormalError> {
        let label = implementation.label();
        let verus = self.verus(implementation)?;
        let specification = match self.specification(implementation, reading, source) {
            Ok(specification) => specification,
            Err(Unwritten::Body(refusals)) => {
                (report.out)(&format!(
                    "FAIL {label}: specified: {} refusal(s)",
                    refusals.len()
                ));
                for refusal in &refusals {
                    (report.detail)(&format!("     {refusal}"));
                }
                outcome.failures.extend(
                    refusals
                        .into_iter()
                        .map(|refusal| format!("{label}: specified: {refusal}")),
                );
                return Ok(());
            }
            Err(Unwritten::Seam(why)) => {
                outcome.refuse(
                    report,
                    format!("{label}: its specification cannot be written: {why}"),
                );
                return Ok(());
            }
        };
        let key = seam_verus::key_of(&verus.pin, implementation, reading, &specification);
        if self
            .store
            .and_then(|store| store.get(&key, Discharger::Verus))
            .is_some()
        {
            (report.out)(&format!("ok   {label}: specified (cached)"));
            return Ok(());
        }
        outcome.runs += 1;
        let ran = self.run_verus(implementation, 0, &specification)?;
        let wrong = if ran.trusted.is_empty() {
            seam_verus::specified(&ran.output, ran.status, reading.names.operations.len())
        } else {
            Some(format!("taken on trust: {}", ran.trusted.join("; ")))
        };
        match wrong {
            None => {
                (report.out)(&format!("ok   {label}: specified"));
                if let Some(store) = self.store {
                    let record = seam_verus::record_of(
                        &key,
                        &verus.pin,
                        &label,
                        &reading.names.operations,
                        &ran.output,
                    );
                    if let Err(problem) = store.put(&record) {
                        (report.detail)(&format!("the discharge cache was not written: {problem}"));
                    }
                }
            }
            Some(why) => {
                (report.out)(&format!("FAIL {label}: specified: {why}"));
                (report.detail)(&format!(
                    "the whole output: {}\n{}",
                    ran.log.display(),
                    tail(&ran.output)
                ));
                outcome.failures.push(format!("{label}: specified: {why}"));
            }
        }
        Ok(())
    }

    /// What Verus makes of `text`, the `run`th mutant of the body of
    /// `implementation`, a pure seam's: refused where its specification does
    /// not verify.
    fn mutant_specified(
        &self,
        implementation: &Implementation,
        reading: &crate::SeamReading,
        text: &str,
        run: usize,
    ) -> Result<MutantSpecified, FormalError> {
        let specification = match self.specification(implementation, reading, text) {
            Ok(specification) => specification,
            Err(Unwritten::Body(refusals)) => {
                return Ok(MutantSpecified::Refused(format!(
                    "by the specification: {}",
                    refusals.first().map_or("", String::as_str)
                )))
            }
            Err(Unwritten::Seam(why)) => return Ok(MutantSpecified::Unwritten(why)),
        };
        let ran = self.run_verus(implementation, run, &specification)?;
        if !ran.trusted.is_empty() {
            return Ok(MutantSpecified::Held(format!(
                "taken on trust: {}",
                ran.trusted.join("; ")
            )));
        }
        Ok(match super::proofs::mutant_judged(&ran.output) {
            None => MutantSpecified::Refused("by the specification".to_string()),
            Some(why) => {
                MutantSpecified::Held(format!("{why} (the whole output: {})", ran.log.display()))
            }
        })
    }

    /// Judge one implementation: the body as the tree holds it, then each
    /// mutant.
    fn implementation(
        &self,
        implementation: &Implementation,
        outcome: &mut Outcome,
        report: &mut Report<'_>,
    ) -> Result<(), FormalError> {
        let label = implementation.label();
        // The seam, its harness and every mutant's are read under the limits
        // the deployment builds it with, for the whole of its judgement.
        let _limits = crate::limits::scope(&implementation.limits);
        let reading = match seam_of(self.root, implementation) {
            Ok(reading) => reading,
            Err(refusal) => {
                outcome.refuse(report, refusal);
                return Ok(());
            }
        };
        let source = match std::fs::read_to_string(self.root.join(&implementation.file)) {
            Ok(source) => source,
            Err(e) => {
                outcome.refuse(
                    report,
                    format!("{label}: {}: cannot be read: {e}", implementation.file),
                );
                return Ok(());
            }
        };
        let staged = self.staged(implementation)?;
        let harnesses = harnesses_of(&reading.names);

        outcome.runs += 1;
        let (read, messages) = self.read(&staged, implementation, &reading, &source)?;
        let harness = match read {
            Read::Unexpanded(messages) => {
                let kept = self.keep(implementation, 0, &messages)?;
                let refusal = format!(
                    "{}: {}: the rule: the crate does not expand, so the rule reads nothing of the body (the whole output: {})",
                    implementation.file,
                    implementation.ty,
                    kept.display()
                );
                (report.out)(&format!("FAIL {label}: complete"));
                (report.detail)(&format!("     {refusal}"));
                outcome.incomplete.push(refusal);
                return Ok(());
            }
            Read::Refused(refusals) => {
                (report.out)(&format!(
                    "FAIL {label}: complete: {} refusal(s)",
                    refusals.len()
                ));
                for refusal in &refusals {
                    (report.detail)(&format!("     {refusal}"));
                    if refusal.contains(": clause 5: ") {
                        (report.out)(&format!("--   an unjudged premise: {refusal}"));
                    }
                }
                outcome.incomplete.extend(refusals);
                return Ok(());
            }
            Read::Admitted(Err(why)) => {
                outcome.refuse(
                    report,
                    format!("{label}: its harness cannot be written: {why}"),
                );
                return Ok(());
            }
            Read::Admitted(Ok(harness)) => harness,
        };
        (report.out)(&format!("ok   {label}: complete"));

        let key = match self.built_from(&staged)? {
            Some(built) => Some(key_of(self.pin, implementation, &reading, &harness, &built)),
            None => {
                (report.detail)(&format!(
                    "     {label}: a package it is built from lies outside the work tree, so the discharge cache is not used"
                ));
                None
            }
        };
        let cached = key
            .as_ref()
            .zip(self.store)
            .and_then(|(key, store)| store.get(key, Discharger::Kani));
        if cached.is_some() {
            for (what, _) in &harnesses {
                (report.out)(&format!("ok   {label}: {what} (cached)"));
            }
            (report.out)(&format!("ok   {label}: covered (cached)"));
        } else {
            let filter = format!("{HARNESS_MODULE}::");
            let (proved, output) = self
                .kani
                .prove(&staged.crate_dir, &staged.target, &filter)?;
            let kept = self.keep(implementation, 0, &format!("{messages}\n{output}"))?;
            let judged = if proved.built() {
                verdicts(&proved, &harnesses)
            } else {
                vec![(
                    "built".to_string(),
                    Some(
                        "Kani built nothing: the crate with its harness does not compile"
                            .to_string(),
                    ),
                )]
            };
            let mut held = true;
            for (what, why) in &judged {
                match why {
                    None => (report.out)(&format!("ok   {label}: {what}")),
                    Some(why) => {
                        held = false;
                        (report.out)(&format!("FAIL {label}: {what}: {why}"));
                        outcome.failures.push(format!("{label}: {what}: {why}"));
                    }
                }
            }
            if !held {
                (report.detail)(&format!(
                    "the whole output: {}\n{}",
                    kept.display(),
                    tail(&output)
                ));
            }
            if let (true, Some(key), Some(store)) = (held, &key, self.store) {
                let record = record_of(key, self.pin, &label, &proved, &harnesses, &output);
                if let Err(problem) = store.put(&record) {
                    (report.detail)(&format!("the discharge cache was not written: {problem}"));
                }
            }
        }
        if reading.pure {
            self.specify(implementation, &reading, &source, outcome, report)?;
        }

        for (n, mutant) in implementation.mutants.iter().enumerate() {
            outcome.runs += 1;
            let run = n + 1;
            let what = format!("{label}: refused: {}", mutant.breaks);
            let text = source.replacen(&mutant.from, &mutant.to, 1);
            let (read, messages) = self.read(&staged, implementation, &reading, &text)?;
            let (by, admitted) = match read {
                Read::Unexpanded(messages) => {
                    let kept = self.keep(implementation, run, &messages)?;
                    outcome.refuse(
                        report,
                        format!(
                            "{label}: mutant \"{}\": does not build, so it shows nothing (the whole output: {})",
                            mutant.breaks,
                            kept.display()
                        ),
                    );
                    continue;
                }
                Read::Refused(refusals) => (
                    Some(format!(
                        "by the rule: {}",
                        refusals.first().map_or("", String::as_str)
                    )),
                    false,
                ),
                Read::Admitted(Err(why)) => {
                    outcome.refuse(
                        report,
                        format!(
                            "{label}: mutant \"{}\": its harness cannot be written: {why}",
                            mutant.breaks
                        ),
                    );
                    continue;
                }
                Read::Admitted(Ok(_)) => {
                    let filter = format!("{HARNESS_MODULE}::");
                    let (proved, output) =
                        self.kani
                            .prove(&staged.crate_dir, &staged.target, &filter)?;
                    let kept = self.keep(implementation, run, &format!("{messages}\n{output}"))?;
                    if !proved.built() {
                        outcome.refuse(
                            report,
                            format!(
                                "{label}: mutant \"{}\": does not build, so it shows nothing (the whole output: {})",
                                mutant.breaks,
                                kept.display()
                            ),
                        );
                        continue;
                    }
                    (
                        verdicts(&proved, &harnesses)
                            .into_iter()
                            .find_map(|(verdict, why)| {
                                why.map(|why| format!("by {verdict}: {why}"))
                            }),
                        true,
                    )
                }
            };
            // A mutant of a pure seam's body the rule admits is refused by
            // Verus too (the amendment in order step 7).
            let specified = if admitted && reading.pure {
                outcome.runs += 1;
                match self.mutant_specified(implementation, &reading, &text, run)? {
                    MutantSpecified::Unwritten(why) => {
                        outcome.refuse(
                            report,
                            format!(
                                "{label}: mutant \"{}\": its specification cannot be written: {why}",
                                mutant.breaks
                            ),
                        );
                        continue;
                    }
                    other => Some(other),
                }
            } else {
                None
            };
            let mut refused_by = Vec::new();
            let mut held = Vec::new();
            match by {
                Some(by) => refused_by.push(by),
                None => held.push(
                    "the proof holds of it, so it says nothing of what the mutant breaks"
                        .to_string(),
                ),
            }
            match specified {
                Some(MutantSpecified::Refused(by)) => refused_by.push(by),
                Some(MutantSpecified::Held(why)) => held.push(format!("specified: {why}")),
                Some(MutantSpecified::Unwritten(_)) | None => {}
            }
            if held.is_empty() {
                (report.out)(&format!("ok   {what} ({})", refused_by.join("; ")));
            }
            for why in held {
                (report.out)(&format!("FAIL {what}: {why}"));
                outcome.failures.push(format!("{what}: {why}"));
            }
        }
        Ok(())
    }
}

/// The last lines of `output`, which a failure's report shows.
fn tail(output: &str) -> String {
    let lines: Vec<&str> = output.lines().collect();
    lines[lines.len().saturating_sub(30)..].join("\n")
}

/// The files of the work tree a discharge is a function of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuiltFrom {
    /// Every file of the packages the crate is built from, by its path from
    /// the work tree's root, with its bytes.
    pub files: Vec<(String, Vec<u8>)>,
    /// The lock file of the crate's workspace.
    pub lock: Vec<u8>,
}

/// The directories of the packages the crate at `crate_dir` is built from
/// that are no package of a registry, each from `tree`, the root of the copy
/// of the work tree, as `cargo metadata` describes them. None where one lies
/// outside the copy, or the crate is not found.
pub fn local_packages(
    metadata: &Value,
    crate_dir: &Path,
    tree: &Path,
) -> Option<BTreeSet<PathBuf>> {
    let roots: Vec<PathBuf> = [tree.to_path_buf(), tree.canonicalize().unwrap_or_default()]
        .into_iter()
        .filter(|root| !root.as_os_str().is_empty())
        .collect();
    let within = |path: &Path| -> Option<PathBuf> {
        roots
            .iter()
            .find_map(|root| path.strip_prefix(root).ok().map(Path::to_path_buf))
    };
    let wanted = within(&crate_dir.join("Cargo.toml"))?;
    let packages = metadata.get("packages")?.as_array()?;
    // Each local package's directory from the tree, by its id; None for one
    // outside it.
    let mut local: BTreeMap<String, Option<PathBuf>> = BTreeMap::new();
    let mut start = None;
    for package in packages {
        let id = package.get("id")?.as_str()?.to_string();
        let manifest = Path::new(package.get("manifest_path")?.as_str()?);
        let inside = within(manifest);
        if inside.as_deref() == Some(wanted.as_path()) {
            start = Some(id.clone());
        }
        if package.get("source").is_none_or(Value::is_null) {
            local.insert(
                id,
                inside.map(|manifest| manifest.parent().map(Path::to_path_buf).unwrap_or_default()),
            );
        }
    }
    let nodes: BTreeMap<String, Vec<String>> = metadata
        .get("resolve")?
        .get("nodes")?
        .as_array()?
        .iter()
        .filter_map(|node| {
            let id = node.get("id")?.as_str()?.to_string();
            let deps = node
                .get("deps")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|dep| dep.get("pkg").and_then(Value::as_str).map(str::to_string))
                .collect();
            Some((id, deps))
        })
        .collect();
    let mut dirs = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut next = vec![start?];
    while let Some(id) = next.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        if let Some(dir) = local.get(&id) {
            dirs.insert(dir.clone()?);
            next.extend(nodes.get(&id).into_iter().flatten().cloned());
        }
    }
    Some(dirs)
}

/// The key of a discharge of `implementation` (the amendment of order step 3,
/// item 10): the pinned Kani and the Rust release it runs on, this reader and
/// the rule, the implementation as declared, the limits it is built with
/// where it names any (the amendment for the first seam written above another,
/// item 4), the seam's documents, its harness, and the files of the work tree
/// it is built from. An implementation of no limits has the key it had before
/// an implementation could name them.
fn key_of(
    pin: &KaniPin,
    implementation: &Implementation,
    reading: &crate::SeamReading,
    harness: &str,
    built: &BuiltFrom,
) -> Key {
    let mut inputs = KeyInputs::of(Discharger::Kani)
        .field("tool.version", pin.version.as_bytes())
        .field("tool.sha256", pin.sha256.as_bytes())
        .field("tool.toolchain", pin.toolchain.as_bytes())
        .field("reader", kani::READER.as_bytes())
        .field("rule", seam_rule::RULE_VERSION.to_string().as_bytes())
        .field("lane", implementation.lane.as_bytes())
        .field("crate", implementation.krate.as_bytes())
        .field("type", implementation.ty.as_bytes())
        .field("file", implementation.file.as_bytes())
        .field("interface", implementation.interface.as_bytes())
        .field("harness", harness.as_bytes())
        .field("lock", &built.lock);
    if !implementation.limits.is_empty() {
        inputs = inputs.field("limits", implementation.limits.canonical().as_bytes());
    }
    for (name, text) in &reading.documents {
        inputs = inputs.field(&format!("document {name}"), text.as_bytes());
    }
    for (path, bytes) in &built.files {
        inputs = inputs.field(&format!("built from {path}"), bytes);
    }
    inputs.key()
}

/// The record of a discharge: the harnesses Kani verified and the covers each
/// satisfied.
fn record_of(
    key: &Key,
    pin: &KaniPin,
    label: &str,
    proved: &kani::Reading,
    harnesses: &[(String, String)],
    output: &str,
) -> Record {
    let covers: Vec<(String, u64)> = harnesses
        .iter()
        .map(|(function, _)| {
            let held = proved
                .harness(&format!("{HARNESS_MODULE}::{function}"))
                .and_then(|harness| harness.covers)
                .map_or(0, |(_, held)| held);
            (function.clone(), held)
        })
        .collect();
    let entries: Vec<Value> = covers
        .iter()
        .map(|(function, held)| serde_json::json!({"name": function, "covers": held}))
        .collect();
    let result = serde_json::json!({ "harnesses": entries });
    Record::discharged(
        key,
        Discharger::Kani,
        label,
        discharge::Tool {
            name: "kani".to_string(),
            version: pin.version.clone(),
            sha256: pin.sha256.clone(),
        },
        BTreeMap::from([
            ("harnesses".to_string(), covers.len() as u64),
            (
                "covers".to_string(),
                covers.iter().map(|(_, held)| held).sum(),
            ),
        ]),
        output.as_bytes(),
        result,
    )
}

/// Judge every implementation `manifest_path` declares. Each verdict's line
/// goes to `report` as it is reached.
pub fn check(
    manifest_path: &Path,
    options: &Options,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let shown = manifest_path.display().to_string();
    let (manifest, root) = read_manifest(manifest_path)?;
    let problems = declared(&manifest, &root);
    if !problems.is_empty() {
        for problem in &problems {
            (report.out)(&format!("FAIL {problem}"));
        }
        return Err(FormalError::Declaration {
            manifest: shown,
            problems,
        });
    }
    let premises = unjudged_premises(
        &root,
        &statecharts_of(&manifest),
        &implementations_of(&manifest),
    )
    .map_err(|problems| FormalError::Declaration {
        manifest: shown.clone(),
        problems,
    })?;
    for premise in &premises {
        (report.out)(&format!("--   an unjudged premise: {premise}"));
    }
    let pin = toolchain::pinned().kani;
    let kani = Kani::admitted(&pin, options.megabytes)?;
    let store = match Store::local() {
        Ok(store) => Some(store),
        Err(err) => {
            (report.detail)(&format!("the discharge cache is not used: {err}"));
            None
        }
    };
    let logs = super::log_dir_of(
        &root,
        std::env::var_os("CARGO_TARGET_DIR").as_deref(),
        "kani",
    );
    (report.out)(&format!(
        "kani {} on Rust {}: {} megabytes of data for each process",
        pin.version, pin.toolchain, options.megabytes
    ));
    // Verus is admitted where an implementation is of a pure seam (the
    // amendment in order step 7); a seam that cannot be read is refused when
    // its implementation is judged.
    let verus = if implementations_of(&manifest)
        .iter()
        .any(|implementation| is_pure(&root, implementation) == Ok(true))
    {
        let verus = Verus::admitted()?;
        (report.out)(&format!(
            "verus {} on Rust {}",
            verus.pin.version, verus.pin.toolchain
        ));
        Some(verus)
    } else {
        None
    };
    let verus_logs = super::log_dir_of(
        &root,
        std::env::var_os("CARGO_TARGET_DIR").as_deref(),
        "verus",
    );
    let judge = Judge {
        root: &root,
        kani: &kani,
        pin: &pin,
        store: store.as_ref(),
        logs: &logs,
        verus: verus.as_ref(),
        verus_logs: &verus_logs,
    };
    let mut outcome = Outcome::default();
    for implementation in implementations_of(&manifest) {
        judge.implementation(&implementation, &mut outcome, report)?;
    }
    if !outcome.declaration.is_empty() {
        return Err(FormalError::Declaration {
            manifest: shown,
            problems: outcome.declaration,
        });
    }
    if !outcome.incomplete.is_empty() {
        return Err(FormalError::SeamHarnessIncomplete {
            manifest: shown,
            refusals: outcome.incomplete,
        });
    }
    if !outcome.failures.is_empty() {
        return Err(FormalError::Verdict {
            manifest: shown,
            runs: outcome.runs,
            failures: outcome.failures,
        });
    }
    (report.out)("every implementation is as declared");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// One change of a manifest, by what it breaks.
    type Mutation = (&'static str, fn(&mut Value));

    const SEAM: &str = "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" \
                        xmlns:sce=\"http://sce.dev/ext\"\n       version=\"1.0\" \
                        sce:kind=\"seam\" name=\"link_tx\">\n</scxml>\n";
    const BODY: &str = "pub struct CopyingLinkTx;\n\nfn tx() {\n    send(staged.as_slice());\n}\n";
    const NAME: &str = "CopyingLinkTx of seams/link_tx.scxml";
    /// The file of `crate::generated::link_tx`, the interface [`example`]'s
    /// body compiles against.
    const INTERFACE: &str = "bodies/src/generated/link_tx.rs";

    /// A statechart that imports no seam: an act of its host's own, and a
    /// host-run invocation of a type of its own.
    const ACTING: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="waiting" name="acting">
  <state id="waiting">
    <onentry>
      <sce:action name="notify" effect="notice"/>
    </onentry>
    <invoke type="x-app-host" id="ask"/>
  </state>
</scxml>
"#;

    /// A seam of one operation of no result, which [`CALLER`] imports.
    const STOCK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="stock">
  <sce:world>
    <sce:call name="take" result="uint16">
      <sce:param name="wanted" type="uint16"/>
      <sce:ensure cond="result &lt;= wanted"/>
    </sce:call>
  </sce:world>
  <sce:operation name="release">
    <sce:param name="count" type="uint16"/>
  </sce:operation>
</scxml>
"#;

    /// A statechart that imports [`STOCK`] and calls its operation by an act.
    const CALLER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="acting" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="stock.scxml" as="stock"/>
  <datamodel>
    <data id="want" sce:type="uint16" expr="3"/>
  </datamodel>
  <state id="acting">
    <onentry>
      <sce:action name="stock.release" effect="notice"><sce:arg name="count" expr="want"/></sce:action>
    </onentry>
  </state>
</scxml>
"#;

    fn schema() -> Value {
        serde_json::from_str(include_str!(
            "../../../schemas/sce-formal-seams.v1.schema.json"
        ))
        .expect("the seams schema is JSON")
    }

    fn validator(schema: &Value) -> jsonschema::JSONSchema {
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(schema)
            .expect("the seams schema compiles")
    }

    /// A manifest the declaration admits of [`Fixture`]'s tree.
    fn example() -> Value {
        json!({"v": 1, "implementations": [{
            "seam": "seams/link_tx.scxml",
            "lane": "rust",
            "crate": "bodies",
            "type": "CopyingLinkTx",
            "file": "bodies/src/link_tx_bodies.rs",
            "interface": "crate::generated::link_tx",
            "mutants": [{
                "breaks": "the frame is sent, not the copy",
                "from": "staged.as_slice()",
                "to": "frame.as_slice()"
            }]
        }]})
    }

    /// A work tree of one seam and one crate holding a body of it.
    struct Fixture {
        dir: WorkDir,
    }

    impl Fixture {
        fn new() -> Self {
            let fixture = Self {
                dir: WorkDir::new("test-seams").expect("a working directory"),
            };
            fixture.put("seams/link_tx.scxml", SEAM);
            fixture.put("bodies/Cargo.toml", "[package]\nname = \"bodies\"\n");
            fixture.put("bodies/src/link_tx_bodies.rs", BODY);
            fixture.generate_interface(&Limits::none());
            fixture
        }

        /// Write the interface the body compiles against as `generate` heads
        /// the unit of the seam under `limits`: the digest of the seam's input
        /// closure with them folded in.
        fn generate_interface(&self, limits: &Limits) {
            let _limits = crate::limits::scope(limits);
            let seam = self.root().join("seams/link_tx.scxml");
            let closure =
                drift::InputClosure::of(&[seam.as_path()], drift::ClosureOptions::default())
                    .expect("the seam's input closure");
            let unit = drift::prepend_or_replace_header(
                "pub trait LinkTx {}\n",
                &drift::DriftHeader::of(&closure),
                "//",
            );
            self.put(INTERFACE, &unit);
        }

        fn root(&self) -> &Path {
            self.dir.path()
        }

        fn put(&self, name: &str, text: &str) {
            let path = self.root().join(name);
            std::fs::create_dir_all(path.parent().expect("a directory")).expect("made");
            std::fs::write(path, text).expect("written");
        }

        fn declared(&self, manifest: &Value) -> Vec<String> {
            declared(
                &parse(&manifest.to_string()).expect("a manifest"),
                self.root(),
            )
        }
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(SEAMS_SCHEMA_STATUS),
            "schemas/sce-formal-seams.v1.schema.json x-sce-schema-status disagrees with \
             SEAMS_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    /// Turns red if a manifest the judge admits leaves its schema: a key
    /// renamed on one side, a lane spelled otherwise, or the version moved on
    /// one side alone.
    #[test]
    fn a_seams_manifest_validates_against_the_wire_schema() {
        let fixture = Fixture::new();
        assert_eq!(
            fixture.declared(&example()),
            Vec::<String>::new(),
            "the control: the declaration admits the manifest"
        );
        let schema = schema();
        let validator = validator(&schema);
        let manifest = example();
        let found: Vec<String> = match validator.validate(&manifest) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(schema["properties"]["v"]["const"], json!(1));
        let mut naming = example();
        naming["statecharts"] = json!(["charts/acting.scxml"]);
        fixture.put("charts/acting.scxml", ACTING);
        assert_eq!(
            fixture.declared(&naming),
            Vec::<String>::new(),
            "the declaration admits a manifest that names a statechart"
        );
        assert!(
            validator.validate(&naming).is_ok(),
            "the schema admits a manifest that names a statechart"
        );
        let mut limited = example();
        limited["implementations"][0]["limits"] = json!({"frame_max": 2048});
        fixture.generate_interface(&Limits::parse(["frame_max=2048"]).expect("a limit"));
        assert_eq!(
            fixture.declared(&limited),
            Vec::<String>::new(),
            "the declaration admits a manifest that names the limits its interface was generated at"
        );
        assert!(
            validator.validate(&limited).is_ok(),
            "the schema admits a manifest that names limits"
        );
    }

    /// Turns red if the schema accepts a manifest the judge refuses: each
    /// case changes one thing of a manifest first shown valid.
    #[test]
    fn the_seams_schema_rejects_what_the_judge_refuses() {
        let schema = schema();
        let validator = validator(&schema);
        let whole = example();
        assert!(
            validator.validate(&whole).is_ok(),
            "the control manifest must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 18] = [
            ("statecharts that are no list", |v| {
                v["statecharts"] = json!("charts/acting.scxml")
            }),
            ("a statechart named twice", |v| {
                v["statecharts"] = json!(["charts/acting.scxml", "charts/acting.scxml"])
            }),
            ("a tool pinned in it", |v| {
                v["kani"] = json!({"version": "0.68.0"})
            }),
            ("another version", |v| v["v"] = json!(2)),
            ("the lane of order step 4", |v| {
                v["implementations"][0]["lane"] = json!("c11")
            }),
            ("an unknown key of an implementation", |v| {
                v["implementations"][0]["owner"] = json!("x")
            }),
            ("no mutant", |v| {
                v["implementations"][0]["mutants"] = json!([])
            }),
            ("a mutant of no text", |v| {
                v["implementations"][0]["mutants"][0]["from"] = json!("")
            }),
            ("a mutant that does not say what it breaks", |v| {
                v["implementations"][0]["mutants"][0]["breaks"] = json!("")
            }),
            ("an interface of one segment", |v| {
                v["implementations"][0]["interface"] = json!("link_tx")
            }),
            ("a type that holds a space", |v| {
                v["implementations"][0]["type"] = json!("Generic<A, B>")
            }),
            ("a body that is no Rust file", |v| {
                v["implementations"][0]["file"] = json!("bodies/src/link_tx_bodies.c")
            }),
            ("an implementation that names no interface", |v| {
                v["implementations"][0]
                    .as_object_mut()
                    .expect("an object")
                    .remove("interface");
            }),
            ("an interface outside the body's crate", |v| {
                v["implementations"][0]["interface"] = json!("link_runtime::generated::link_tx")
            }),
            ("limits that are no object", |v| {
                v["implementations"][0]["limits"] = json!(["frame_max=64"])
            }),
            ("a limit of zero", |v| {
                v["implementations"][0]["limits"] = json!({"frame_max": 0})
            }),
            ("a limit past 32 bits", |v| {
                v["implementations"][0]["limits"] = json!({"frame_max": 4_294_967_296_u64})
            }),
            ("a limit of a name no bound is written with", |v| {
                v["implementations"][0]["limits"] = json!({"Frame": 64})
            }),
        ];
        for (case, change) in cases {
            let mut changed = whole.clone();
            change(&mut changed);
            assert!(
                validator.validate(&changed).is_err(),
                "{case} must be refused"
            );
        }
    }

    /// Turns red if the declaration lets through a manifest the judge cannot
    /// prove, or refuses it for another reason than the one it has.
    #[test]
    fn the_declaration_refuses_what_the_judge_cannot_prove() {
        let fixture = Fixture::new();
        let refused = |change: fn(&mut Value)| {
            let mut manifest = example();
            change(&mut manifest);
            fixture.declared(&manifest)
        };
        assert_eq!(
            refused(|v| v["implementations"][0]["lane"] = json!("c11")),
            [format!(
                "{NAME}: the lane c11 is judged from order step 4 of docs/adr/0170 on, and a \
                 declaration of it is refused until then"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["mutants"][0]["from"] = json!("frame.len()")),
            [format!(
                "{NAME}: mutant \"the frame is sent, not the copy\": its text is there 0 times"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["file"] = json!("bodies/src/main.rs")),
            [format!(
                "{NAME}: bodies/src/main.rs is no module of the library of bodies: a Rust file \
                 under bodies/src, but its main.rs and its bin"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["seam"] = json!("bodies/Cargo.toml")),
            [
                "CopyingLinkTx of bodies/Cargo.toml: bodies/Cargo.toml is no seam document \
                 (sce:kind=\"seam\")"
            ]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["interface"] = json!("link_tx")),
            [format!(
                "{NAME}: link_tx is no path of a module: two segments or more, each a name"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["note"] = json!("x")),
            [format!("{NAME}: unknown key note")]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["interface"] =
                json!("link_runtime::generated::link_tx")),
            [format!(
                "{NAME}: link_runtime::generated::link_tx does not start at the root of the \
                 body's crate, crate::, so the file of the interface the body compiles against \
                 is not found"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["interface"] = json!("crate::generated::link_rx")),
            [format!(
                "{NAME}: crate::generated::link_rx: neither bodies/src/generated/link_rx.rs nor \
                 bodies/src/generated/link_rx/mod.rs is there, so no interface is found for the \
                 body to compile against"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["limits"] = json!({"frame_max": 0})),
            [format!(
                "{NAME}: limit `frame_max` is `0`, which is not a positive whole number that \
                 fits 32 bits"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["limits"] = json!({"Frame": 64})),
            [format!(
                "{NAME}: `Frame` is not a limit name: a lower-case letter, then lower-case \
                 letters, digits and underscores"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["limits"] = json!(["frame_max=64"])),
            [format!(
                "{NAME}: limits is [\"frame_max=64\"], and what it holds is the number of each \
                 bound it moves, by its name"
            )]
        );
        assert_eq!(
            refused(|v| v["kani"] = json!("0.68.0")),
            [
                "the manifest names \"kani\", which it does not declare: a tool is pinned by \
                 the judge (docs/adr/0146, D3)"
            ]
        );
        assert_eq!(
            refused(|v| v["statecharts"] = json!(["charts/missing.scxml"])),
            ["the statechart charts/missing.scxml: no such file"]
        );
        assert_eq!(
            refused(|v| v["statecharts"] = json!(["seams/link_tx.scxml"])),
            ["the statechart seams/link_tx.scxml is a seam document, which an implementation names"]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["mutants"] = json!([])),
            [format!(
                "{NAME}: no mutant, so nothing shows that its proof can fail"
            )]
        );
        let mut twice = example();
        let again = twice["implementations"][0].clone();
        twice["implementations"]
            .as_array_mut()
            .expect("a list")
            .push(again);
        assert_eq!(
            fixture.declared(&twice),
            [format!(
                "{NAME}: bodies/src/link_tx_bodies.rs is declared twice of it"
            )]
        );
    }

    /// Turns red if a premise no seam covers goes unlisted, or one a seam
    /// covers is listed: an act of a statechart that imports no seam, a
    /// host-run invocation of another type than `sce:seam`, and a seam
    /// imported with no implementation are listed; an act through a seam, and
    /// a seam an implementation is declared of, are not.
    #[test]
    fn the_premises_no_seam_covers_are_listed() {
        let fixture = Fixture::new();
        fixture.put("charts/acting.scxml", ACTING);
        fixture.put("charts/stock.scxml", STOCK);
        fixture.put("charts/caller.scxml", CALLER);
        let charts = [
            "charts/acting.scxml".to_string(),
            "charts/caller.scxml".to_string(),
        ];
        assert_eq!(
            unjudged_premises(fixture.root(), &charts, &[]).expect("both statecharts are read"),
            [
                "charts/acting.scxml: <invoke type=\"x-app-host\" id=\"ask\"> in the state \
                 waiting: a host-run invocation no seam covers",
                "charts/acting.scxml: <sce:action name=\"notify\"> in the state waiting: a host \
                 operation no seam covers",
                "charts/caller.scxml: the seam charts/stock.scxml, imported as stock: no \
                 implementation of it is declared",
            ]
        );
        let implemented = Implementation {
            seam: "charts/./stock.scxml".to_string(),
            lane: RUST.to_string(),
            krate: "bodies".to_string(),
            ty: "Stock".to_string(),
            file: "bodies/src/stock.rs".to_string(),
            interface: "crate::generated::stock".to_string(),
            mutants: Vec::new(),
            limits: Limits::none(),
        };
        assert_eq!(
            unjudged_premises(
                fixture.root(),
                &["charts/caller.scxml".to_string()],
                &[implemented]
            )
            .expect("the statechart is read"),
            Vec::<String>::new(),
            "a seam an implementation is declared of, and an act through it, are no premise"
        );
        assert_eq!(
            unjudged_premises(fixture.root(), &["charts/missing.scxml".to_string()], &[])
                .map_err(|problems| problems.len()),
            Err(1),
            "a statechart that cannot be read is a problem of the declaration"
        );
    }

    /// An implementation's limits are the ones the interface its body compiles
    /// against was generated at (docs/adr/0170, the amendment for the first seam
    /// written above another, item 4). Turns red if the declaration admits an
    /// interface generated at other limits than the implementation names (the
    /// `interface_problem` call of [`declared`] dropped, or the digest taken
    /// outside the implementation's limits in `generated_digest`), or refuses
    /// the one generated at them, or reads an interface of no header as one
    /// generated from the seam.
    #[test]
    fn an_interface_generated_at_other_limits_is_the_manifest_not_as_the_tree() {
        let fixture = Fixture::new();
        let at = |limits: Value| {
            let mut manifest = example();
            manifest["implementations"][0]["limits"] = limits;
            manifest
        };
        let not_as_the_tree = |problems: Vec<String>, limits: &str| {
            assert_eq!(problems.len(), 1, "{problems:?}");
            let prefix = format!(
                "{NAME}: {INTERFACE} is not seams/link_tx.scxml generated {limits}: its source-hash is "
            );
            assert!(
                problems[0].starts_with(&prefix)
                    && problems[0].contains("the manifest is not as the tree"),
                "{problems:?}"
            );
        };
        assert_eq!(
            fixture.declared(&example()),
            Vec::<String>::new(),
            "the control: the interface is generated with no limit, and the manifest names none"
        );
        not_as_the_tree(
            fixture.declared(&at(json!({"frame_max": 2048}))),
            "at frame_max=2048",
        );

        fixture.generate_interface(&Limits::parse(["frame_max=2048"]).expect("a limit"));
        assert_eq!(
            fixture.declared(&at(json!({"frame_max": 2048}))),
            Vec::<String>::new(),
            "the interface generated at the limits the manifest names is the one declared"
        );
        not_as_the_tree(fixture.declared(&example()), "with no limit");
        not_as_the_tree(
            fixture.declared(&at(json!({"frame_max": 64}))),
            "at frame_max=64",
        );

        fixture.put(INTERFACE, "pub trait LinkTx {}\n");
        assert_eq!(
            fixture.declared(&example()),
            [format!(
                "{NAME}: {INTERFACE} carries no SCE-GENERATED header, so nothing says the \
                 interface the body compiles against was generated from seams/link_tx.scxml"
            )]
        );
    }

    /// A verdict is kept under the limits it was reached at (docs/adr/0170, the
    /// amendment for the first seam written above another, item 4), so a
    /// verdict reached at 64 is never read for 2048. Turns red if the limits
    /// leave the key (the `limits` field of [`key_of`] dropped), or the
    /// report's name of an implementation drops them.
    #[test]
    fn a_verdict_is_kept_under_the_limits_it_was_reached_at() {
        let pin = KaniPin {
            version: "0.68.0".to_string(),
            toolchain: "nightly-2025-11-21".to_string(),
            url: "https://example.invalid/kani.tar.gz".to_string(),
            sha256: "0".repeat(64),
        };
        let reading = crate::SeamReading {
            names: crate::forge::generator::SeamRustNames {
                operations_trait: "LinkTx".to_string(),
                world_trait: "LinkTxWorld".to_string(),
                abstraction_trait: "LinkTxAbstraction".to_string(),
                operations: vec!["tx".to_string()],
                world_calls: Vec::new(),
                handles: Vec::new(),
                byte_strings: Vec::new(),
                texts: Vec::new(),
                enumerations: Vec::new(),
                below: Vec::new(),
            },
            documents: vec![("seams/link_tx.scxml".to_string(), SEAM.to_string())],
            pure: false,
        };
        let declared = implementations_of(&parse(&example().to_string()).expect("a manifest"));
        let at = |words: &[&str]| Implementation {
            limits: Limits::parse(words).expect("limits"),
            ..declared[0].clone()
        };
        let key = |implementation: &Implementation| {
            key_of(
                &pin,
                implementation,
                &reading,
                "the harness",
                &BuiltFrom::default(),
            )
        };
        assert_ne!(
            key(&at(&["frame_max=64"])),
            key(&at(&["frame_max=2048"])),
            "a verdict at 64 is kept apart from one at 2048"
        );
        assert_ne!(
            key(&at(&[])),
            key(&at(&["frame_max=64"])),
            "a verdict at a named number is kept apart from one as written"
        );
        assert_eq!(
            key(&at(&["frame_max=2048"])),
            key(&at(&["frame_max=2048"])),
            "one set of limits is one key"
        );
        assert_eq!(at(&[]).label(), NAME);
        assert_eq!(
            at(&["frame_max=2048", "burst=4"]).label(),
            format!("{NAME} at burst=4 frame_max=2048")
        );
    }

    /// Turns red if a file is read as another module of its crate than the
    /// one Rust compiles it as, or a file that is no module of the library is
    /// read as one.
    #[test]
    fn a_file_is_the_module_its_path_names_in_the_library() {
        let path = |parts: &[&str]| Some(parts.iter().map(|p| p.to_string()).collect::<Vec<_>>());
        assert_eq!(module_path("c", "c/src/lib.rs"), path(&[]));
        assert_eq!(module_path("c", "c/src/a.rs"), path(&["a"]));
        assert_eq!(module_path("c", "c/src/a/b/mod.rs"), path(&["a", "b"]));
        assert_eq!(module_path("c", "c/src/main.rs"), None);
        assert_eq!(module_path("c", "c/src/bin/tool.rs"), None);
        assert_eq!(module_path("c", "c/tests/a.rs"), None);
        assert_eq!(module_path("c", "c/src/a.c"), None);
        assert_eq!(module_path("c", "c/src/link-tx.rs"), None);
    }

    /// Turns red if the copy of the work tree writes through to the tree, or
    /// holds the work tree's build directories, or a lock file cargo would
    /// write through a link.
    #[cfg(unix)]
    #[test]
    fn the_copy_links_the_tree_and_writes_only_the_body_and_the_locks() {
        let fixture = Fixture::new();
        fixture.put("Cargo.lock", "# a lock\n");
        fixture.put("bodies/src/other.rs", "pub fn other() {}\n");
        fixture.put("target/debug/built", "built\n");
        fixture.put(".git/HEAD", "ref: refs/heads/main\n");
        let into = WorkDir::new("test-seams-stage").expect("a working directory");
        stage(fixture.root(), into.path(), "bodies/src/link_tx_bodies.rs").expect("staged");
        let kind = |name: &str| {
            std::fs::symlink_metadata(into.path().join(name)).map(|found| found.file_type())
        };
        assert!(
            kind("seams").expect("seams").is_symlink(),
            "a directory beside is linked"
        );
        assert!(
            kind("bodies").expect("bodies").is_dir(),
            "a directory above is made"
        );
        assert!(kind("bodies/src").expect("src").is_dir());
        assert!(kind("bodies/Cargo.toml")
            .expect("the manifest")
            .is_symlink());
        assert!(kind("bodies/src/other.rs")
            .expect("another file")
            .is_symlink());
        assert!(kind("bodies/src/link_tx_bodies.rs")
            .expect("the body")
            .is_file());
        assert!(kind("Cargo.lock").expect("the lock").is_file());
        assert!(
            kind("target").is_err(),
            "the work tree's target is left out"
        );
        assert!(kind(".git").is_err(), "the work tree's .git is left out");
        std::fs::write(into.path().join("bodies/src/link_tx_bodies.rs"), "changed")
            .expect("written");
        assert_eq!(
            std::fs::read_to_string(fixture.root().join("bodies/src/link_tx_bodies.rs"))
                .expect("read"),
            BODY,
            "the work tree is never written"
        );
    }

    /// Turns red if a package of the tree the crate is built from leaves the
    /// key, a package of a registry or one the crate is not built from enters
    /// it, or a package outside the copy is keyed as if the copy held it.
    #[test]
    fn the_key_covers_every_package_of_the_tree_the_crate_is_built_from() {
        let tree = Path::new("/stage/tree");
        let metadata = json!({
            "packages": [
                {"id": "bodies", "manifest_path": "/stage/tree/bodies/Cargo.toml", "source": null},
                {"id": "bytes", "manifest_path": "/stage/tree/libs/bytes/Cargo.toml", "source": null},
                {"id": "other", "manifest_path": "/stage/tree/other/Cargo.toml", "source": null},
                {
                    "id": "serde",
                    "manifest_path": "/home/someone/.cargo/registry/serde/Cargo.toml",
                    "source": "registry+https://github.com/rust-lang/crates.io-index"
                }
            ],
            "resolve": {"nodes": [
                {"id": "bodies", "deps": [{"pkg": "bytes"}, {"pkg": "serde"}]},
                {"id": "bytes", "deps": []},
                {"id": "other", "deps": []},
                {"id": "serde", "deps": []}
            ]}
        });
        assert_eq!(
            local_packages(&metadata, &tree.join("bodies"), tree),
            Some(BTreeSet::from([
                PathBuf::from("bodies"),
                PathBuf::from("libs/bytes")
            ]))
        );
        let mut outside = metadata.clone();
        outside["packages"][1]["manifest_path"] = json!("/elsewhere/bytes/Cargo.toml");
        assert_eq!(
            local_packages(&outside, &tree.join("bodies"), tree),
            None,
            "a package outside the copy is in no key"
        );
    }

    /// Turns red if a document no implementation names leaves the list, an
    /// implementation is listed otherwise than
    /// `<document> <lane> <crate> <type> <checkers>`, or an implementation of a
    /// pure seam is listed without Verus.
    #[test]
    fn the_list_names_each_implementation_and_each_seam_none_implements() {
        let manifest = parse(&example().to_string()).expect("a manifest");
        let implementations = implementations_of(&manifest);
        let documents = BTreeSet::from([
            "seams/link_rx.scxml".to_string(),
            "seams/link_tx.scxml".to_string(),
        ]);
        assert_eq!(
            listing(&documents, &implementations, &BTreeSet::new()),
            [
                "seams/link_rx.scxml",
                "seams/link_tx.scxml rust bodies CopyingLinkTx kani"
            ]
        );
        let pure = BTreeSet::from(["seams/link_tx.scxml".to_string()]);
        assert_eq!(
            listing(&documents, &implementations, &pure),
            [
                "seams/link_rx.scxml",
                "seams/link_tx.scxml rust bodies CopyingLinkTx kani,verus"
            ]
        );
    }

    /// Kani reports a harness successful whose cover nothing reaches. Turns
    /// red if such a run is read as covered, or a harness Kani did not run is
    /// read as held.
    #[test]
    fn each_verdict_is_read_from_its_harness_and_every_cover() {
        let printed = "\
Checking harness m::sce_seam_proof::init...
 ** 2 of 2 cover properties satisfied
VERIFICATION:- SUCCESSFUL
Checking harness m::sce_seam_proof::operation_tx...
Check 3: m::sce_seam_proof::operation_tx.cover.2
\t - Status: UNSATISFIABLE
\t - Description: \"tx answers `dropped`\"
 ** 1 of 2 cover properties satisfied
VERIFICATION:- SUCCESSFUL
";
        let harnesses = [
            ("init".to_string(), "init".to_string()),
            ("operation_tx".to_string(), "step tx".to_string()),
            ("operation_rx".to_string(), "step rx".to_string()),
        ];
        assert_eq!(
            verdicts(&kani::read_output(printed), &harnesses),
            [
                ("init".to_string(), None),
                ("step tx".to_string(), None),
                (
                    "step rx".to_string(),
                    Some("Kani checked no harness of it".to_string())
                ),
                (
                    "covered".to_string(),
                    Some(
                        "not satisfied: operation_tx: tx answers `dropped`; operation_rx: not run"
                            .to_string()
                    )
                ),
            ]
        );
    }
}
