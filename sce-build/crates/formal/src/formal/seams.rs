// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of a seams manifest, `sce-codegen formal seams` (docs/adr/0170, D6,
//! and the amendment of order step 3, items 1, 2 and 8 to 11): every
//! implementation of a seam the manifest names, proved against the seam's
//! contracts by the harness the generator writes of them.
//!
//! - COMPLETE: the rule of D5 admits the body, read in its crate as the Rust
//!   release Kani runs on expands it ([`super::seam_rule`]), or, of a C11 body,
//!   in the goto program CBMC checks ([`super::seam_rule_c11`]). A body it refuses
//!   is `formal/seam-harness-incomplete`, and no harness of it runs: a harness
//!   unwound to constant bounds would be no complete proof of it.
//! - INIT and STEP: the harness of the init, and that of each operation, each
//!   reported `VERIFICATION:- SUCCESSFUL` by the pinned Kani.
//! - COVERED: every cover of every harness satisfied, read by its status.
//! - SPECIFIED, of a Rust implementation of a pure seam alone (one of no
//!   abstract state, no init and no world; docs/adr/0170, D4, and the
//!   amendment in order step 7): the body verified by the pinned Verus against
//!   the specification the generator writes of the seam's contracts
//!   ([`super::seam_verus`]). Its harness is obligation 2 alone.
//! - Each MUTANT, a change of the body that breaks what a user relies on, is
//!   refused: by the rule, by a harness that fails, or by a cover not
//!   satisfied; and a mutant of a pure seam's Rust body the rule admits is
//!   refused by Verus too, so each of the two proofs is shown able to fail. A
//!   mutant made `in` the seam's document changes the contracts the harness
//!   is written from and leaves the body as the tree holds it: a world call's
//!   frame that lists a field the tree's does not, refused by the proof of a
//!   body that relies on the frame. A mutant whose text is not in its file
//!   once, made in another file than the body or its seam, or that does not
//!   build, shows nothing, and is refused as a declaration.
//!
//! A run that names the directory of its tools (`--tools`) declares every input it
//! has (docs/adr/0238, D3): the tools, and the packages of a registry the bodies
//! are built from (`--crates`, [`packages`]), beside the tree. Such a judgement
//! looks for no tool elsewhere, gives each run of one closed surroundings
//! ([`super::tools`]), and reads no discharge kept on the machine, which is no
//! input it declares: the build that runs it keeps the verdict.
//!
//! Each lane's checkers are one [`Prover`]: Kani, and Verus beside it for a
//! pure seam, of a Rust body; CBMC of a C11 one. The judge reads every verdict
//! and every mutant of each through it, in one vocabulary.
//!
//! Every path of a manifest is read from the root the judge is given, and no
//! repository is asked which files are there (docs/adr/0238, D3). What a
//! judgement of each implementation reads of the tree is one account
//! ([`inputs`]): `--list-units` prints it with its key ([`units()`]), a discharge
//! of the body is kept under it, and the body is judged in a directory of its
//! own that holds the account's files and nothing else (docs/adr/0170, the
//! amendment of order step 3, item 1), so the harness is the child module of
//! the copy of the body's file, the tree is never written, and a file the
//! account lacks is not there for a checker to read.
//!
//! An implementation whose every verdict held is kept in the discharge cache
//! under [`Discharger::Kani`] (item 10), and a later run whose every input is
//! the same reads it instead of running Kani; a pure seam's specification
//! that verified is kept under [`Discharger::Verus`] alike. A refused mutant
//! is a refutation, which the store never keeps, so every mutant is judged on
//! every run.
//!
//! An implementation names the limits its deployment builds it with (the
//! amendment for the first seam written above another, item 4), or names
//! none and is built at the limits of the run that reads the manifest, the
//! ones a build writes once for every command (`--limits`; docs/adr/0050,
//! the amendment of 2026-12-08): its seam is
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
//! `--list` writes every seam document under the root and each
//! implementation the manifest names of it, with the checkers that judge it
//! (item 11, the amendment in order step 7 and the amendment of order step 4).
//!
//! A C11 implementation (the amendment of order step 4) is judged alike, by
//! the pinned CBMC: the harness the generator writes of the seam stands beside
//! its copy of the tree, one translation unit that includes the seam's header
//! and the copy of the body, which `goto-cc` compiles with the other files the implementation
//! names; the rule of D5 reads the goto program
//! ([`super::seam_rule_c11`]), CBMC checks each function of the harness
//! ([`super::cbmc`]), and a discharge is kept under [`Discharger::Cbmc`]. Its
//! interface is the seam's header, held to the seam generated at its limits as
//! a Rust unit is. Every C11 body is admitted under the premise that it is
//! called from one context at a time, which the judge lists as unjudged.
//!
//! Beside the bodies D5 refuses, the judge lists every premise no seam covers
//! in the statecharts the manifest names (the amendment of order step 6, item
//! 10): each `<sce:action>` of a statechart that imports no seam, each
//! host-run `<invoke>` of another type than `sce:seam`, and each seam a
//! statechart imports of which the manifest declares no implementation; and
//! beside them each C11 body, admitted under its premise. A premise the
//! manifest's `assumed` names is listed with the reason it gives, and one it
//! does not name refuses the judgement before any tool is admitted where the
//! run asks for it (`--refuse-premises`, docs/adr/0238, D3): the build of a
//! deployment holds no verdict that rests on a premise no one named
//! ([`premises`]).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use std::time::Instant;

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

use super::cbmc::{self, Cbmc};
use super::discharge::{self, Conclusion, Discharger, Key, KeyInputs, Record, Store};
use super::kani::{self, Kani};
use super::models::Report;
use super::seam_rule;
use super::seam_rule_c11;
use super::seam_verus::{self, Verus};
use super::shards;
use super::toolchain::{self, CbmcPin, KaniPin};
use super::tools::{Surroundings, Tools};
use super::units::{self, Held, Kind, Listed};
use super::{FormalError, WorkDir};
use crate::forge::drift;
use crate::forge::generator::{
    C11Harness, C11HarnessTarget, HarnessTarget, VerusTarget, HARNESS_MODULE,
};
use crate::limits::{LimitError, Limits};

pub mod inputs;
pub mod packages;
pub mod premises;

use inputs::{Account, Tree};
use packages::Archives;
use premises::Premise;

/// The surface's stability (docs/adr/0146, D5; `SCE_WIRE_CONTRACTS.md`), which the
/// header of `schemas/sce-formal-seams.v1.schema.json` repeats.
pub const SEAMS_SCHEMA_STATUS: &str = "pre-release";

/// The keys an implementation of the lane `rust` holds.
const IMPLEMENTATION_KEYS: &[&str] = &[
    "seam",
    "lane",
    "crate",
    "type",
    "file",
    "interface",
    "mutants",
];
/// The keys an implementation of the lane `c11` holds (the amendment of order
/// step 4).
const C11_IMPLEMENTATION_KEYS: &[&str] =
    &["seam", "lane", "prefix", "file", "interface", "mutants"];
/// The keys an implementation may leave out: `limits`, whose absence is the
/// seam at the limits of the run (`limits_of`), and `weight` (`weight_of`).
const OPTIONAL_KEYS: &[&str] = &["limits", WEIGHT];
/// The key that says what the judgement of an implementation weighs in a plan
/// of parts ([`shard_units`]).
const WEIGHT: &str = "weight";
/// The keys an implementation of the lane `c11` may leave out beside them:
/// `sources` and `include`, whose absence is no other file and no directory.
const C11_OPTIONAL_KEYS: &[&str] = &["sources", "include"];
/// The keys of an implementation that each name one thing by a text.
const NAMING_KEYS: &[&str] = &[
    "seam",
    "lane",
    "crate",
    "type",
    "file",
    "interface",
    "prefix",
];
/// The keys a list line is written of, which hold no space.
const LISTED_KEYS: &[&str] = &["seam", "crate", "type", "file", "prefix"];
const MUTANT_KEYS: &[&str] = &["breaks", "from", "to"];
/// What a mutant may name besides: the seam's document, where the change is
/// made in the contracts the harness is written from rather than in the body.
const OPTIONAL_MUTANT_KEYS: &[&str] = &["in"];

/// The lane of Rust bodies, proved by Kani.
pub const RUST: &str = "rust";
/// The lane of C11 bodies, proved by CBMC (the amendment of order step 4).
pub const C11: &str = "c11";

/// What a judgement of every implementation that holds ends by saying.
const AS_DECLARED: &str = "every implementation is as declared";

/// What a verdict names Kani by.
const KANI: &str = "Kani";
/// What a verdict names CBMC by.
const CBMC: &str = "CBMC";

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
    /// The statecharts the repository runs, each a path from the root the
    /// judge is given, whose premises no seam covers the judge lists (docs/adr/0170, the
    /// amendment of order step 6, item 10).
    #[serde(default)]
    pub statecharts: Option<Value>,
    /// The premises the repository takes on trust, each named by what it is
    /// with the reason it gives (docs/adr/0238, D3): held to their shape by
    /// [`premises::problems`].
    #[serde(default)]
    pub assumed: Option<Value>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// One declared implementation, read from its entry once the declaration
/// holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Implementation {
    /// The seam document, from the root.
    pub seam: String,
    /// The lane of the body, with what it names of it.
    pub lane: Lane,
    /// The file of its body, from the root.
    pub file: String,
    /// What the body compiles against: of a Rust body, the path of the module
    /// the seam's Rust unit is; of a C11 body, the seam's header, from the
    /// root.
    pub interface: String,
    pub mutants: Vec<Mutant>,
    /// The numbers its deployment builds the seam's units with, by the name of
    /// each bound they move (the amendment for the first seam written above
    /// another, item 4): its entry's, or the run's where the entry names
    /// none (`limits_of`); none for the seam as written.
    pub limits: Limits,
    /// What its judgement weighs in a plan of parts ([`shard_units`]): its
    /// entry's `weight` (`weight_of`). No verdict and no key of one is of it.
    pub weight: u64,
}

/// The lane of an implementation, and what it names of the body there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lane {
    /// A Rust body, proved by Kani.
    Rust {
        /// The package's directory, from the root.
        krate: String,
        /// The implementing type as the body's module writes it.
        ty: String,
    },
    /// A C11 body, proved by CBMC (the amendment of order step 4).
    C11 {
        /// The prefix of every name of the seam's header, `<seam>`.
        prefix: String,
        /// The other C files the body is compiled with, from the root.
        sources: Vec<String>,
        /// The directories the body's headers are searched in, from the work
        /// tree's root.
        include: Vec<String>,
    },
}

impl Lane {
    /// The lane's name, as a manifest spells it.
    pub fn name(&self) -> &'static str {
        match self {
            Lane::Rust { .. } => RUST,
            Lane::C11 { .. } => C11,
        }
    }

    /// What a refusal of the rule names the body by beside its file: the
    /// implementing type of a Rust body, the prefix of a C11 one.
    pub fn named(&self) -> &str {
        match self {
            Lane::Rust { ty, .. } => ty,
            Lane::C11 { prefix, .. } => prefix,
        }
    }
}

impl Implementation {
    /// The name of its unit in a list of units: its lane and the file of its
    /// body, with the type or the prefix it is implemented by, which name one
    /// implementation of a manifest.
    pub fn unit(&self) -> String {
        format!("{}/{} [{}]", self.lane.name(), self.file, self.lane.named())
    }

    /// What a report names it by: the implementing type of a Rust body, or the
    /// file of a C11 one, and the seam, with the limits beside the seam where
    /// it is built with any, so a verdict is never reported for another number.
    pub fn label(&self) -> String {
        let named = match &self.lane {
            Lane::Rust { ty, .. } => ty.as_str(),
            Lane::C11 { .. } => self.file.as_str(),
        };
        if self.limits.is_empty() {
            format!("{named} of {}", self.seam)
        } else {
            format!(
                "{named} of {} at {}",
                self.seam,
                self.limits.words().join(" ")
            )
        }
    }
}

/// One change of a body, or of the contracts of its seam, that the judge must
/// refuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    pub breaks: String,
    pub from: String,
    pub to: String,
    /// The seam's document, from the root, where the change is
    /// made in it (a mutant `in` the seam): the harness is then written from
    /// the changed contracts over the body as the tree holds it, as a world
    /// that changes a field its call's frame does not list is (docs/adr/0170,
    /// the amendment that states the frame, item 6). None for the body's file.
    pub within: Option<String>,
}

/// How to judge a manifest's implementations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options<'a> {
    /// The digest of the sources of the generator the judge is part of, which
    /// a discharge it keeps names as its writer.
    pub generator: &'static str,
    /// The directory every path of the manifest is read from.
    pub root: &'a Path,
    /// The megabytes of data a checker and each process it starts may use.
    pub megabytes: u64,
    /// Where a statechart the manifest names finds a fragment it splices by
    /// name, after its own directory: the directories its build searches
    /// (`generate --include-dir`), in their order.
    pub include_dirs: &'a [PathBuf],
    /// Refuse the judgement, before any tool is admitted, while a premise no
    /// seam judges is named by no assumption (`formal/premise-unjudged`,
    /// docs/adr/0238, D3): the policy of a deployment's build. Without it each
    /// such premise is listed and judges nothing.
    pub refuse_premises: bool,
    /// The implementations other runs judge, each alone ([`alone`]), by the names
    /// `--list-units` gives them. Where any is named the run judges the
    /// declaration and its premises and no body, so it admits no tool, and it
    /// refuses the names unless they are the manifest's implementations, each and
    /// no other. None named is a run that judges every body itself.
    pub apart: &'a [String],
    /// The directory of the tools the run declares as its inputs; None for the
    /// account's ([`Tools`]).
    pub tools: Option<&'a Path>,
    /// The directory of the archives of the packages of a registry the run
    /// declares beside its tools ([`Archives`]).
    pub crates: Option<&'a Path>,
    /// The part `(k, N)` of the implementations the run judges
    /// ([`shard_units`]); None for every one. The declaration and the premises
    /// are judged whole in every part, and a run whose bodies are judged
    /// `apart` has no part to take.
    pub shard: Option<(usize, usize)>,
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
/// fits 32 bits by each name, as `sce-codegen --limit name=N` takes one; or
/// every reason it is no such object. An entry that names none is built at
/// the limits of the run that reads the manifest (`--limits`, `--limit`;
/// docs/adr/0050, the amendment of 2026-12-08), which a build writes once for
/// every command: the seam as written where the run is given none. An entry
/// that names its limits names them whole, and the run's are not laid under.
fn limits_of(entry: &BTreeMap<String, Value>) -> Result<Limits, Vec<String>> {
    let Some(given) = entry.get("limits") else {
        return Ok(crate::limits::current());
    };
    let Some(given) = given.as_object() else {
        return Err(vec![format!(
            "limits is {given}, and what it holds is the number of each bound it moves, by its name"
        )]);
    };
    Limits::from_object(given)
        .map_err(|refused| refused.iter().map(LimitError::to_string).collect())
}

/// What the judgement of an implementation weighs in a plan of parts, by its
/// entry: its `weight`, a positive whole number that fits 32 bits, in the
/// unit its manifest weighs every body in (the seconds a judgement took, say);
/// one for its proof and one for each mutant where the entry names none; or why
/// what it names is no such number.
fn weight_of(entry: &BTreeMap<String, Value>) -> Result<u64, String> {
    let Some(given) = entry.get(WEIGHT) else {
        let mutants = entry.get("mutants").and_then(Value::as_array);
        return Ok(1 + mutants.map_or(0, Vec::len) as u64);
    };
    given
        .as_u64()
        .filter(|weight| (1..=u64::from(u32::MAX)).contains(weight))
        .ok_or_else(|| {
            format!(
                "weight is {given}, and what it holds is a positive whole number that fits 32 bits"
            )
        })
}

/// `entry`, an implementation's in a manifest, as a key holds it and as
/// [`alone`] writes it: whole, but for its weight, which says how long the
/// judgement takes and nothing of what is judged. So a weight measured anew
/// proves no body again.
fn without_its_weight(entry: &Value) -> Value {
    let mut entry = entry.clone();
    if let Some(keys) = entry.as_object_mut() {
        keys.remove(WEIGHT);
    }
    entry
}

/// The file of the module `module` of the library of the crate at `krate`, a
/// path from the crate's root with `crate` left out, from the root:
/// `<krate>/src/a/b.rs` or `<krate>/src/a/b/mod.rs`, the files
/// [`module_path()`] reads as `a::b`; or why there is none.
pub fn interface_file(root: &Path, krate: &str, module: &[String]) -> Result<String, String> {
    let base = format!("{krate}/src/{}", module.join("/"));
    let candidates = [format!("{base}.rs"), format!("{base}/mod.rs")];
    candidates
        .iter()
        .find(|file| crate::confine::exists(&root.join(file)))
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
/// `seam` generated under `limits`, or None where it is (the amendment for the
/// first seam written above another, item 4).
fn interface_problem(
    root: &Path,
    seam: &str,
    krate: &str,
    module: &[String],
    limits: &Limits,
) -> Option<String> {
    match interface_file(root, krate, module) {
        Ok(file) => header_problem(root, seam, &file, limits),
        Err(problem) => Some(problem),
    }
}

/// Why the generated unit at `file`, from the root, is not the seam
/// at `seam` generated under `limits`, or None where it is: its header states
/// the digest `generate` heads the seam's units with under them. A Rust unit and
/// a C11 header are held to it alike.
fn header_problem(root: &Path, seam: &str, file: &str, limits: &Limits) -> Option<String> {
    let Ok(text) = crate::confine::read_to_string(&root.join(file)) else {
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

/// What the manifest and the files it names get wrong, with no checker run.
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
                match crate::confine::read_to_string(&root.join(chart)) {
                    Err(_) => problems.push(format!("the statechart {chart}: no such file")),
                    Ok(text) if SEAM_KIND.is_match(&text) => problems.push(format!(
                        "the statechart {chart} is a seam document, which an implementation names"
                    )),
                    Ok(_) => {}
                }
            }
        }
        Some(other) => problems.push(format!(
            "the manifest's statecharts is {other}, and what it names is a list of paths from the root"
        )),
    }
    problems.extend(premises::problems(manifest));
    let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();
    for entry in &manifest.implementations {
        let lane = text_of(entry, "lane").unwrap_or_default();
        let seam = text_of(entry, "seam").unwrap_or_default();
        // A C11 body is named by its file, and a Rust body by its type.
        let (keys, optional, by, also): (&[&str], &[&str], &str, &str) = if lane == C11 {
            (C11_IMPLEMENTATION_KEYS, C11_OPTIONAL_KEYS, "file", "prefix")
        } else {
            (IMPLEMENTATION_KEYS, &[], "type", "type")
        };
        let named = text_of(entry, by).unwrap_or_default();
        let name = format!("{} of {}", or_unknown(&named), or_unknown(&seam));
        for key in keys {
            if !entry.contains_key(*key) {
                problems.push(format!("{name}: missing key {key}"));
            }
        }
        for key in entry.keys() {
            if !keys.contains(&key.as_str())
                && !OPTIONAL_KEYS.contains(&key.as_str())
                && !optional.contains(&key.as_str())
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
        if let Err(problem) = weight_of(entry) {
            problems.push(format!("{name}: {problem}"));
        }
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
        if !lane.is_empty() && lane != RUST && lane != C11 {
            problems.push(format!(
                "{name}: {lane:?} is no lane an implementation of a seam is judged in"
            ));
        }
        let mut seam_held = false;
        let mut seam_text = None;
        if !seam.is_empty() {
            match crate::confine::read_to_string(&root.join(&seam)) {
                Err(_) => problems.push(format!("{name}: {seam}: no such file")),
                Ok(text) if !SEAM_KIND.is_match(&text) => problems.push(format!(
                    "{name}: {seam} is no seam document (sce:kind=\"seam\")"
                )),
                Ok(text) => {
                    seam_held = true;
                    seam_text = Some(text);
                }
            }
        }
        let declaration = Declaration {
            entry,
            root,
            name: &name,
            seam: &seam,
            seam_held,
            limits: limits.as_ref(),
        };
        let body = if lane == C11 {
            declaration.c11(&mut problems)
        } else {
            declaration.rust(&mut problems)
        };
        let file = text_of(entry, "file").unwrap_or_default();
        let twice = text_of(entry, also).unwrap_or_default();
        if !file.is_empty()
            && !twice.is_empty()
            && !seen.insert((lane.clone(), file.clone(), twice))
        {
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
            let whole = MUTANT_KEYS
                .iter()
                .chain(OPTIONAL_MUTANT_KEYS)
                .all(|key| mutant.get(*key).is_none_or(Value::is_string))
                && MUTANT_KEYS.iter().all(|key| mutant.get(*key).is_some())
                && keys.iter().all(|k| {
                    MUTANT_KEYS.contains(&k.as_str()) || OPTIONAL_MUTANT_KEYS.contains(&k.as_str())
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
            // A mutant `in` the seam changes the document the body is held to,
            // and no other file.
            let changed = match mutant.get("in").and_then(Value::as_str) {
                None => body.as_deref(),
                Some(within) if within == seam => seam_text.as_deref(),
                Some(within) => {
                    problems.push(format!(
                        "{name}: mutant \"{breaks}\": is made in {within}, which is not the seam {seam} the body is held to"
                    ));
                    continue;
                }
            };
            if let Some(text) = changed {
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

/// One implementation's entry as the declaration reads it: what it is named
/// by, its seam, whether that is a seam document, and its limits where they
/// hold.
struct Declaration<'a> {
    entry: &'a BTreeMap<String, Value>,
    root: &'a Path,
    name: &'a str,
    seam: &'a str,
    seam_held: bool,
    limits: Option<&'a Limits>,
}

impl Declaration<'_> {
    /// What the declaration gets wrong of a Rust implementation's crate, body
    /// and interface, into `problems`; the body's text where it is read.
    fn rust(&self, problems: &mut Vec<String>) -> Option<String> {
        let (entry, root, name) = (self.entry, self.root, self.name);
        let krate = text_of(entry, "crate").unwrap_or_default();
        let crate_held =
            !krate.is_empty() && crate::confine::exists(&root.join(&krate).join("Cargo.toml"));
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
                match crate::confine::read_to_string(&root.join(&file)) {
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
        if let (true, true, Some(module), Some(limits)) =
            (self.seam_held, crate_held, &module, self.limits)
        {
            problems.extend(
                interface_problem(root, self.seam, &krate, module, limits)
                    .map(|problem| format!("{name}: {problem}")),
            );
        }
        body
    }

    /// What the declaration gets wrong of a C11 implementation (the amendment
    /// of order step 4): its prefix, its body, the other files it is compiled
    /// with, the directories its headers are searched in, and its header, which
    /// must be the seam generated at its limits, into `problems`; the body's
    /// text where it is read.
    fn c11(&self, problems: &mut Vec<String>) -> Option<String> {
        let (entry, root, name) = (self.entry, self.root, self.name);
        let prefix = text_of(entry, "prefix").unwrap_or_default();
        if !prefix.is_empty() && !IDENT.is_match(&prefix) {
            problems.push(format!(
                "{name}: the prefix {prefix} is no C name, which every name of the seam's header begins"
            ));
        }
        let file = text_of(entry, "file").unwrap_or_default();
        let mut body = None;
        if !file.is_empty() {
            if !file.ends_with(".c") {
                problems.push(format!("{name}: {file} is no C file (.c)"));
            } else {
                match crate::confine::read_to_string(&root.join(&file)) {
                    Ok(text) => body = Some(text),
                    Err(_) => problems.push(format!("{name}: {file}: no such file")),
                }
            }
        }
        let interface = text_of(entry, "interface").unwrap_or_default();
        if !interface.is_empty() {
            if !interface.ends_with(".h") {
                problems.push(format!(
                    "{name}: {interface} is no C header (.h), the seam's header the body compiles against"
                ));
            } else if let (true, Some(limits)) = (self.seam_held, self.limits) {
                problems.extend(
                    header_problem(root, self.seam, &interface, limits)
                        .map(|problem| format!("{name}: {problem}")),
                );
            }
        }
        let mut named: BTreeSet<String> = BTreeSet::from([file.clone()]);
        for (key, what) in [("sources", "C file"), ("include", "directory")] {
            match entry.get(key) {
                None => {}
                Some(Value::Array(items)) => {
                    for item in items {
                        let Some(path) = item
                            .as_str()
                            .filter(|path| !path.is_empty() && !path.contains(char::is_whitespace))
                        else {
                            problems.push(format!(
                                "{name}: the {what} {item} of {key} is no path: a text of at least one character, with no space"
                            ));
                            continue;
                        };
                        // What a directory holds is what the body is built from, and
                        // its account's to read (`inputs`).
                        if key == "sources"
                            && !(path.ends_with(".c") && crate::confine::exists(&root.join(path)))
                        {
                            problems.push(format!("{name}: {path} of {key}: no such {what}"));
                        }
                        if !named.insert(path.to_string()) {
                            problems.push(format!("{name}: {path} is named twice"));
                        }
                    }
                }
                Some(other) => problems.push(format!(
                    "{name}: {key} is {other}, and what it holds is a list of paths from the root"
                )),
            }
        }
        body
    }
}

/// The texts of the list `key` of `entry` holds.
fn texts_of(entry: &BTreeMap<String, Value>, key: &str) -> Vec<String> {
    entry
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

pub fn implementations_of(manifest: &Manifest) -> Vec<Implementation> {
    manifest
        .implementations
        .iter()
        .map(|entry| Implementation {
            seam: text_of(entry, "seam").unwrap_or_default(),
            lane: match text_of(entry, "lane").as_deref() {
                Some(C11) => Lane::C11 {
                    prefix: text_of(entry, "prefix").unwrap_or_default(),
                    sources: texts_of(entry, "sources"),
                    include: texts_of(entry, "include"),
                },
                _ => Lane::Rust {
                    krate: text_of(entry, "crate").unwrap_or_default(),
                    ty: text_of(entry, "type").unwrap_or_default(),
                },
            },
            file: text_of(entry, "file").unwrap_or_default(),
            interface: text_of(entry, "interface").unwrap_or_default(),
            limits: limits_of(entry).unwrap_or_default(),
            weight: weight_of(entry).unwrap_or(1),
            mutants: entry
                .get("mutants")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|m| Mutant {
                    breaks: m["breaks"].as_str().unwrap_or("").to_string(),
                    from: m["from"].as_str().unwrap_or("").to_string(),
                    to: m["to"].as_str().unwrap_or("").to_string(),
                    within: m.get("in").and_then(Value::as_str).map(str::to_string),
                })
                .collect(),
        })
        .collect()
}

/// The implementations each of `count` parts of a judgement of `manifest`
/// takes (ADR 0120, D3; docs/adr/0170, "Amended 2026-12-31"), each by the name
/// of its unit ([`Implementation::unit`]), spread by [`shards::plan`] as the
/// parts of a models manifest are. A body and its mutants are one unit, weighed
/// by its `weight`, so the heaviest body is the least the longest part can be.
pub fn shard_units(manifest: &Manifest, count: usize) -> Result<Vec<Vec<String>>, String> {
    let weighed = implementations_of(manifest)
        .iter()
        .map(|implementation| {
            let unit = implementation.unit();
            (implementation.weight, unit.clone(), unit)
        })
        .collect();
    shards::plan(weighed, count)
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

/// `path`, a path from the root, with each `.` dropped and each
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
/// read from the tree at `root` as a build reads it (docs/adr/0170, the
/// amendment of order step 6, item 10), in the order the statecharts are
/// named: by the parser a build reads its own statechart with, which
/// resolves a fragment the statechart splices by name on `include_dirs`
/// after the statechart's own directory (docs/adr/0156, the amendment "a
/// lift is a choice made as a turn opens", "A document is read as its build
/// reads it"), so an act or an invocation a fragment holds is a premise as
/// one written in place is. A statechart that cannot be read is a problem
/// of the declaration, and every one is answered at once.
pub fn unjudged_premises(
    root: &Path,
    statecharts: &[String],
    implementations: &[Implementation],
    include_dirs: &[PathBuf],
) -> Result<Vec<Premise>, Vec<String>> {
    let implemented: BTreeSet<String> = implementations
        .iter()
        .map(|implementation| lexical(Path::new(&implementation.seam)))
        .collect();
    let mut premises = Vec::new();
    let mut problems = Vec::new();
    for chart in statecharts {
        let path = root.join(chart);
        match crate::statechart_parser(include_dirs, None).parse_file(&path.to_string_lossy()) {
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

/// The premises no seam covers in `model`, the statechart at `chart`, sorted by
/// what they say:
/// each `<sce:action>` of a statechart that imports no seam, an operation of
/// its host's own (one that imports a seam calls every action through one);
/// each host-run `<invoke>` of another type than `sce:seam`; and each seam it
/// imports whose document `implemented` does not hold.
fn premises_of(
    chart: &str,
    model: &crate::model::SCXMLModel,
    implemented: &BTreeSet<String>,
) -> Vec<Premise> {
    let mut found: BTreeMap<String, Premise> = BTreeMap::new();
    let mut add = |premise: Premise| {
        found.insert(premise.to_string(), premise);
    };
    if model.imported_seams.is_empty() {
        crate::host_processor_analyzer::walk_model_actions(model, &mut |state, action| {
            if action.action_type == "native_action" {
                add(Premise::Act {
                    chart: chart.to_string(),
                    state: state.to_string(),
                    name: action.native_action_name.clone(),
                });
            }
        });
    }
    for (state, held) in &model.states {
        for invoke in &held.invokes {
            if let crate::model::Invoke::Unsupported(info) = invoke {
                if info.invoke_type != crate::forge::seam_call::SEAM_INVOKE_TYPE {
                    add(Premise::Invocation {
                        chart: chart.to_string(),
                        state: state.to_string(),
                        kind: info.invoke_type.clone(),
                        id: info.base.invoke_id.clone(),
                    });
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
            add(Premise::Seam {
                chart: chart.to_string(),
                seam,
                alias: import.alias.clone(),
            });
        }
    }
    found.into_values().collect()
}

/// The refusal of the manifest at `manifest_path` for `problems`.
fn undeclarable(manifest_path: &Path, problems: Vec<String>) -> FormalError {
    FormalError::Declaration {
        manifest: manifest_path.display().to_string(),
        problems,
    }
}

/// The text of the manifest at `manifest_path`, and the manifest.
fn manifest_at(manifest_path: &Path) -> Result<(String, Manifest), FormalError> {
    let text = crate::confine::read_to_string(manifest_path)
        .map_err(|e| undeclarable(manifest_path, vec![format!("cannot be read: {e}")]))?;
    let manifest = parse(&text).map_err(|problem| undeclarable(manifest_path, vec![problem]))?;
    Ok((text, manifest))
}

/// The manifest at `manifest_path`, read.
pub fn read_manifest(manifest_path: &Path) -> Result<Manifest, FormalError> {
    manifest_at(manifest_path).map(|(_, manifest)| manifest)
}

/// The directory `root` names, as the file system spells it: what every path
/// of the manifest at `manifest_path` is read from.
fn rooted(manifest_path: &Path, root: &Path) -> Result<PathBuf, FormalError> {
    dunce::canonicalize(root).map_err(|e| {
        undeclarable(
            manifest_path,
            vec![format!(
                "the root {} its paths are read from cannot be read: {e}",
                root.display()
            )],
        )
    })
}

/// One implementation as the judge reads it before it admits any tool: what
/// the manifest says of it, whether its seam is pure, and what a judgement of
/// it reads of the tree.
struct Judged {
    implementation: Implementation,
    /// The limits the run gives it beside its entry, where the entry names
    /// none.
    of_the_run: bool,
    pure: bool,
    account: Account,
}

/// One implementation as the declaration alone has it: a [`Judged`] before
/// what its body is built from is read.
struct Named {
    implementation: Implementation,
    of_the_run: bool,
    pure: bool,
    /// The names of the files its seam is read from.
    documents: Vec<String>,
}

/// A manifest whose declaration holds, with what was read to hold it.
struct Opened {
    /// The manifest as JSON.
    value: Value,
    manifest: Manifest,
    /// Its implementations, in their order.
    named: Vec<Named>,
    /// The premises no seam covers in the statecharts it names.
    premises: Vec<Premise>,
    /// Every file its declaration was judged over, by the name a list gives
    /// it, with where it was read: what every judgement of the manifest reads
    /// before it judges any implementation.
    files: BTreeMap<String, PathBuf>,
}

/// What a declaration is judged to: the manifest as JSON and read, its
/// implementations, and the premises.
type Declared = (Value, Manifest, Vec<Named>, Vec<Premise>);

impl Opened {
    /// The manifest at `manifest_path`, held to its declaration over the tree
    /// at `root`, a statechart's fragment found on `include_dirs`. No tool is
    /// admitted.
    fn read(
        manifest_path: &Path,
        root: &Path,
        include_dirs: &[PathBuf],
    ) -> Result<Self, FormalError> {
        let (read, reads) = crate::query::reads_of(|| -> Result<Declared, FormalError> {
            let (text, manifest) = manifest_at(manifest_path)?;
            let value: Value = serde_json::from_str(&text)
                .map_err(|e| undeclarable(manifest_path, vec![e.to_string()]))?;
            let problems = declared(&manifest, root);
            if !problems.is_empty() {
                return Err(undeclarable(manifest_path, problems));
            }
            let implementations = implementations_of(&manifest);
            let mut named = Vec::new();
            let mut problems = Vec::new();
            for (at, implementation) in implementations.iter().enumerate() {
                let (pure, reads) = crate::query::reads_of(|| read_as_judged(root, implementation));
                match pure {
                    Ok(pure) => named.push(Named {
                        implementation: implementation.clone(),
                        of_the_run: value["implementations"][at].get("limits").is_none(),
                        pure,
                        documents: inputs::recorded(root, &reads).into_keys().collect(),
                    }),
                    Err(problem) => problems.push(problem),
                }
            }
            if !problems.is_empty() {
                return Err(undeclarable(manifest_path, problems));
            }
            let premises = unjudged_premises(
                root,
                &statecharts_of(&manifest),
                &implementations,
                include_dirs,
            )
            .map_err(|problems| undeclarable(manifest_path, problems))?;
            Ok((value, manifest, named, premises))
        });
        let (value, manifest, named, premises) = read?;
        Ok(Self {
            value,
            manifest,
            named,
            premises,
            files: inputs::recorded(root, &reads),
        })
    }

    /// Each implementation with what a judgement of it reads of the tree at
    /// `root`, which the declaration alone does not read.
    fn judged(&self, manifest_path: &Path, root: &Path) -> Result<Vec<Judged>, FormalError> {
        let tree = Tree::new(root);
        let mut judged = Vec::new();
        let mut problems = Vec::new();
        for named in &self.named {
            match tree.account(&named.implementation, named.documents.clone()) {
                Ok(account) => judged.push(Judged {
                    implementation: named.implementation.clone(),
                    of_the_run: named.of_the_run,
                    pure: named.pure,
                    account,
                }),
                Err(problem) => {
                    problems.push(format!("{}: {problem}", named.implementation.label()));
                }
            }
        }
        if problems.is_empty() {
            Ok(judged)
        } else {
            Err(undeclarable(manifest_path, problems))
        }
    }

    /// What is wrong with `apart` as the names of the implementations other runs
    /// judge, each alone: every implementation of the manifest is named, and
    /// nothing else is, so that no body is left with no run that judges it.
    fn apart_problems(&self, apart: &[String]) -> Vec<String> {
        let units: BTreeSet<String> = self
            .named
            .iter()
            .map(|named| named.implementation.unit())
            .collect();
        let apart: BTreeSet<&str> = apart.iter().map(String::as_str).collect();
        let unjudged = units
            .iter()
            .filter(|unit| !apart.contains(unit.as_str()))
            .map(|unit| {
                format!("{unit}: no run judges it: --apart names the implementations judged apart, and not this one")
            });
        let unknown = apart
            .iter()
            .filter(|name| !units.contains(**name))
            .map(|name| {
                format!("--apart {name}: no implementation of the manifest is named so; formal seams --list-units names each")
            });
        unjudged.chain(unknown).collect()
    }

    /// The units of a judgement of the manifest at `manifest_path`
    /// (docs/adr/0238, D3): its declaration, then each of `judged`, its
    /// implementations in their order, listed by the judge of `generator`
    /// ([`judge_of`]).
    fn units(
        &self,
        generator: &'static str,
        manifest_path: &Path,
        judged: &[Judged],
    ) -> Result<Vec<Listed>, FormalError> {
        let mut read: Vec<(String, String, Vec<u8>)> = Vec::new();
        for (name, path) in &self.files {
            let bytes = crate::confine::read(path).map_err(|e| {
                undeclarable(manifest_path, vec![format!("{name}: cannot be read: {e}")])
            })?;
            read.push((format!("file {name}"), name.clone(), bytes));
        }
        let held: Vec<Held<'_>> = read
            .iter()
            .map(|(name, path, bytes)| Held {
                name: name.clone(),
                path: path.clone(),
                bytes,
            })
            .collect();
        let mut listed = vec![units::line(
            Kind::Declaration,
            units::shown(&units::declaration_name(manifest_path)),
            1,
            &at_the_limits(&self.value, &crate::limits::current()),
            &held,
            &judge_of(generator, ""),
        )];
        for (at, judged) in judged.iter().enumerate() {
            let implementation = &judged.implementation;
            let entry = without_its_weight(&self.value["implementations"][at]);
            let entry = if judged.of_the_run {
                at_the_limits(&entry, &implementation.limits)
            } else {
                entry
            };
            let held: Vec<Held<'_>> = judged
                .account
                .files()
                .map(|(path, bytes)| Held {
                    name: format!("file {path}"),
                    path: path.to_string(),
                    bytes,
                })
                .collect();
            listed.push(Listed {
                packages: judged.account.packages().to_vec(),
                ..units::line(
                    Kind::Implementation,
                    implementation.unit(),
                    implementation.weight,
                    &entry,
                    &held,
                    &judge_of(generator, checkers(&implementation.lane, judged.pure)),
                )
            });
        }
        Ok(listed)
    }
}

/// `entry`, a part of a manifest, as a key holds it where the run that reads
/// it gives `limits` (`--limits`): the two together, and the entry alone where
/// the run gives none.
fn at_the_limits(entry: &Value, limits: &Limits) -> Value {
    if limits.is_empty() {
        entry.clone()
    } else {
        serde_json::json!({"entry": entry, "limits": limits.words()})
    }
}

/// The judge of a unit whose checkers are `judged_by` ([`checkers`]; none for
/// the declaration). Its digest is of the sources of the generator, by their
/// digest `generator`, which holds the rules and the readers and writes every
/// harness, and of each of those checkers as it is pinned.
fn judge_of(generator: &'static str, judged_by: &str) -> units::Judge {
    let pins = toolchain::pinned();
    let mut parts: Vec<&[u8]> = vec![b"sce-codegen", generator.as_bytes()];
    for checker in judged_by.split(',').filter(|checker| !checker.is_empty()) {
        parts.push(checker.as_bytes());
        match checker {
            "kani" => {
                parts.push(pins.kani.sha256.as_bytes());
                parts.push(pins.kani.toolchain.as_bytes());
            }
            "verus" => {
                parts.push(pins.verus.sha256.as_bytes());
                parts.push(pins.verus.toolchain.as_bytes());
            }
            _ => parts.push(pins.cbmc.sha256.as_bytes()),
        }
    }
    units::Judge {
        generator,
        digest: super::verdicts::digest(&parts),
    }
}

/// The units of a judgement of the manifest at `manifest_path` over the tree
/// at `root` (`--list-units`; docs/adr/0238, D3): the unit of its declaration,
/// then each implementation in the order the judge judges them, each with
/// every file the judge reads when it judges it and the key of those, in the
/// shape of the list of a models manifest (docs/adr/0226). Nothing is judged
/// and no tool is admitted. The lines are of the generator whose sources have
/// the digest `generator`.
pub fn units(
    generator: &'static str,
    manifest_path: &Path,
    root: &Path,
    include_dirs: &[PathBuf],
) -> Result<Vec<Listed>, FormalError> {
    let root = rooted(manifest_path, root)?;
    let opened = Opened::read(manifest_path, &root, include_dirs)?;
    let judged = opened.judged(manifest_path, &root)?;
    opened.units(generator, manifest_path, &judged)
}

/// Write the list of [`units()`] to `report`, one JSON line each.
pub fn list_units(
    generator: &'static str,
    manifest_path: &Path,
    root: &Path,
    include_dirs: &[PathBuf],
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    units::write_lines(
        &units(generator, manifest_path, root, include_dirs)?,
        report,
    )
}

/// The manifest of the implementation `unit` names, as `--list-units` names it,
/// alone: the version of the manifest at `manifest_path` and that one entry, but for
/// its weight (`--alone`; docs/adr/0238, order step 4). A run over it judges that body and no
/// other, so a build that judges each apart gives each run what moves with its own
/// entry alone. The text is of the entry and not of how the manifest spells it, and
/// the tree is not read: the run that is given it holds the entry to its
/// declaration, and the run that judges the rest (`--apart`) holds the manifest.
pub fn alone(manifest_path: &Path, unit: &str) -> Result<String, FormalError> {
    let (text, manifest) = manifest_at(manifest_path)?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| undeclarable(manifest_path, vec![e.to_string()]))?;
    let named: Vec<usize> = implementations_of(&manifest)
        .iter()
        .enumerate()
        .filter(|(_, implementation)| implementation.unit() == unit)
        .map(|(at, _)| at)
        .collect();
    match named.as_slice() {
        [at] => Ok(serde_json::json!({
            "v": value["v"],
            "implementations": [without_its_weight(&value["implementations"][*at])],
        })
        .to_string()),
        [] => Err(undeclarable(
            manifest_path,
            vec![format!(
                "--alone {unit}: no implementation of the manifest is named so; formal seams --list-units names each"
            )],
        )),
        _ => Err(undeclarable(
            manifest_path,
            vec![format!(
                "--alone {unit}: {} implementations of the manifest are named so",
                named.len()
            )],
        )),
    }
}

/// The checkers that judge an implementation in `lane`, as `--list` names
/// them: Kani of a Rust body, and Verus beside it where the seam is pure (the
/// amendment in order step 7); CBMC of a C11 body, the seam pure or not (the
/// amendment of order step 4).
pub fn checkers(lane: &Lane, pure: bool) -> &'static str {
    match (lane, pure) {
        (Lane::Rust { .. }, false) => "kani",
        (Lane::Rust { .. }, true) => "kani,verus",
        (Lane::C11 { .. }, _) => "cbmc",
    }
}

/// The lines of `--list` (the amendment of order step 3, item 11, the
/// amendment in order step 7 and the amendment of order step 4): each
/// implementation of each document, `<document> rust <crate> <type> <checkers>`
/// or `<document> c11 <file> <prefix> <checkers>`, its checkers those of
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
                    let judged_by = checkers(&implementation.lane, pure.contains(document));
                    match &implementation.lane {
                        Lane::Rust { krate, ty } => {
                            format!("{document} {RUST} {krate} {ty} {judged_by}")
                        }
                        Lane::C11 { prefix, .. } => format!(
                            "{document} {C11} {} {prefix} {judged_by}",
                            implementation.file
                        ),
                    }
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

/// The list of `--list` of the manifest at `manifest_path` over the tree at
/// `root`, once its declaration holds.
pub fn list(manifest_path: &Path, root: &Path) -> Result<Vec<String>, FormalError> {
    let root = rooted(manifest_path, root)?;
    let manifest = read_manifest(manifest_path)?;
    let problems = declared(&manifest, &root);
    if !problems.is_empty() {
        return Err(undeclarable(manifest_path, problems));
    }
    let implementations = implementations_of(&manifest);
    let mut pure = BTreeSet::new();
    let mut problems = Vec::new();
    for implementation in &implementations {
        match read_as_judged(&root, implementation) {
            Ok(true) => {
                pure.insert(implementation.seam.clone());
            }
            Ok(false) => {}
            Err(problem) => problems.push(problem),
        }
    }
    if !problems.is_empty() {
        return Err(undeclarable(manifest_path, problems));
    }
    let mut documents = inputs::seam_documents(&root)
        .map_err(|problem| undeclarable(manifest_path, vec![problem]))?;
    documents.extend(implementations.iter().map(|i| i.seam.clone()));
    Ok(listing(&documents, &implementations, &pure))
}

/// Read the seam of `implementation` as its lane's judgement reads it, under the
/// limits it is built with, and answer whether Verus judges the body beside its
/// harness: its lane is Rust and its seam is pure (the amendment in order step
/// 7). Verus judges no C11 body. An error says why the seam cannot be read.
fn read_as_judged(root: &Path, implementation: &Implementation) -> Result<bool, String> {
    if matches!(implementation.lane, Lane::Rust { .. }) {
        return reading(root, implementation).map(|reading| reading.pure);
    }
    let _limits = crate::limits::scope(&implementation.limits);
    seam_of(
        implementation,
        crate::seam_c11_reading_file(
            &root.join(&implementation.seam),
            &[],
            &crate::ForgeCompileOptions::default(),
        ),
    )
    .map(|_| false)
}

/// What was read of the seam of `implementation`, or why nothing was.
fn seam_of<R>(implementation: &Implementation, read: SeamOf<R>) -> Result<R, String> {
    let label = implementation.label();
    match read {
        Ok(Some(reading)) => Ok(reading),
        Ok(None) => Err(format!("{label}: {} is no seam", implementation.seam)),
        Err(err) => Err(format!("{label}: {}: {err}", implementation.seam)),
    }
}

/// The seam of `implementation` as a body of it is read, under the limits the
/// implementation is built with: the names of its Rust unit, whether it is
/// pure, and the documents it is a function of; or why it cannot be read.
pub fn reading(root: &Path, implementation: &Implementation) -> Result<crate::SeamReading, String> {
    let _limits = crate::limits::scope(&implementation.limits);
    seam_of(
        implementation,
        crate::seam_reading_file(
            &root.join(&implementation.seam),
            &[],
            &crate::ForgeCompileOptions::default(),
        ),
    )
}

/// Lay the files of `account`, what a judgement of `implementation` reads, out in
/// a directory of its own, named for `purpose` (the amendment of order step 3,
/// item 1): the directory, which ends with what is answered, and the tree
/// within it, each file at its path from the root.
fn copied(
    purpose: &str,
    implementation: &Implementation,
    account: &Account,
) -> Result<(WorkDir, PathBuf), FormalError> {
    let dir = WorkDir::new(purpose)?;
    let tree = dir.path().join("tree");
    account
        .stage(&tree)
        .map_err(|e| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!(
                "cannot lay what {} reads out in {}: {e}",
                implementation.label(),
                tree.display()
            ),
        })?;
    Ok((dir, tree))
}

/// `text`, written of files in `places`, with none of those places in it: a key
/// holds what a harness says and not the directory it was run in, so one
/// judgement has one key wherever its tree stands.
fn placeless(text: &str, places: &[&Path]) -> String {
    places.iter().fold(text.to_string(), |text, place| {
        text.replace(&*place.to_string_lossy(), "")
    })
}

/// The documents a seam is a function of, one read by a whole path named by
/// its path from `root`.
fn from_root(documents: Vec<(String, String)>, root: &Path) -> Vec<(String, String)> {
    documents
        .into_iter()
        .map(|(name, text)| match Path::new(&name) {
            path if path.is_absolute() => (inputs::name_of(root, path), text),
            _ => (name, text),
        })
        .collect()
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

/// The checker a lane proves its bodies with: what a verdict names it by, what
/// the function of a harness is found by in its reading, before the
/// function's name, and what its discharges are kept under.
#[derive(Debug, Clone)]
pub struct Checker {
    pub name: &'static str,
    pub qualifier: String,
    pub discharger: Discharger,
    pub tool: discharge::Tool,
}

impl Checker {
    /// Kani, which finds a harness by its path in the harness's module.
    pub fn kani(pin: &KaniPin) -> Self {
        Self {
            name: KANI,
            qualifier: format!("{HARNESS_MODULE}::"),
            discharger: Discharger::Kani,
            tool: discharge::Tool {
                name: "kani".to_string(),
                version: pin.version.clone(),
                sha256: pin.sha256.clone(),
            },
        }
    }

    /// CBMC, which finds a harness by its function's name.
    pub fn cbmc(pin: &CbmcPin) -> Self {
        Self {
            name: CBMC,
            qualifier: String::new(),
            discharger: Discharger::Cbmc,
            tool: discharge::Tool {
                name: "cbmc".to_string(),
                version: pin.version.clone(),
                sha256: pin.sha256.clone(),
            },
        }
    }
}

/// Each verdict of one run of the harnesses (the amendment of order step 3,
/// item 9), in order: what it names (`init`, `step <op>`, `covered`), and
/// why it did not hold, or None. `checker` is the checker that ran them.
pub fn verdicts(
    reading: &kani::Reading,
    harnesses: &[(String, String)],
    checker: &Checker,
) -> Vec<(String, Option<String>)> {
    let mut verdicts = Vec::new();
    let mut uncovered = Vec::new();
    for (function, what) in harnesses {
        let harness = reading.harness(&format!("{}{function}", checker.qualifier));
        let why = match harness {
            None => Some(format!("{} checked no harness of it", checker.name)),
            Some(harness) => match harness.verified {
                Some(true) => None,
                Some(false) if harness.failed.is_empty() => Some("refused".to_string()),
                Some(false) => Some(format!("refused: {}", harness.failed.join("; "))),
                None => Some(format!("{} printed no verdict of it", checker.name)),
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

/// One Rust implementation's copy of the tree, and where its runs are kept.
struct Staged {
    dir: WorkDir,
    crate_dir: PathBuf,
    body: PathBuf,
    harness: PathBuf,
    target: PathBuf,
    /// What each run of a tool in the copy is given.
    given: Surroundings,
}

/// The copy of `account` for `implementation`, a Rust body of the crate at
/// `krate`, judged by `tools`, with the packages of a registry it is built from
/// beside it where the run declares them.
fn staged(
    tools: &Tools,
    archives: &Archives,
    implementation: &Implementation,
    account: &Account,
    krate: &str,
) -> Result<Staged, FormalError> {
    let (dir, tree) = copied("kani-seam", implementation, account)?;
    let given = tools.surroundings(dir.path())?;
    if given.are_closed() {
        archives.lay_out(account.packages(), &given)?;
    }
    Ok(Staged {
        crate_dir: tree.join(krate),
        body: tree.join(&implementation.file),
        harness: dir.path().join(format!("{HARNESS_MODULE}.rs")),
        target: dir.path().join("target"),
        given,
        dir,
    })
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
    /// The body did not build for the rule to read; what the tools said.
    Unbuilt(String),
    /// The rule refused the body, one line per refusal.
    Refused(Vec<String>),
    /// The rule admitted the body; its harness, or why none could be written.
    Admitted(Result<String, String>),
}

/// What a lane does for the judge of one implementation (docs/adr/0170, D6,
/// and the amendment of order step 4): read a text of the body against the
/// rule of D5, writing its harness where the rule admits it; run the harness
/// last written; and key a discharge of the body as the tree holds it. The
/// judge's steps, the verdicts and the mutants, are one for every lane.
trait Prover {
    /// The checker it proves a body with.
    fn checker(&self) -> &Checker;
    /// The functions of its harness, each by what its verdict names it: the
    /// init's, then each operation's.
    fn harnesses(&self) -> &[(String, String)];
    /// What a refusal says of a body that does not build for the rule.
    fn unbuilt(&self) -> &'static str;
    /// What a run that built nothing says of it.
    fn unproved(&self) -> &'static str;
    /// Write `text` as the body and read it against the rule, its harness
    /// written from `seam`, a text of the seam's document, where one is given
    /// (a mutant `in` the seam), and from the document the tree holds
    /// otherwise; with what the tools said.
    fn read(&self, text: &str, seam: Option<&str>) -> Result<(Read, String), FormalError>;
    /// Run the harness last written, and read what the checker printed: None
    /// where nothing was built; with the whole of it.
    fn prove(&self) -> Result<(Option<kani::Reading>, String), FormalError>;
    /// The key of a discharge of the body the tree holds, whose harness is
    /// `harness`.
    fn discharge_key(&self, harness: &str) -> Key;
    /// The verdict `specified` of the body as the tree holds it, `source`,
    /// where a second checker judges it beside the harness: Verus, of a Rust
    /// body of a pure seam (the amendment in order step 7). No lane's other
    /// body has one.
    fn specify(
        &self,
        _source: &str,
        _outcome: &mut Outcome,
        _report: &mut Report<'_>,
    ) -> Result<(), FormalError> {
        Ok(())
    }
    /// What that second checker makes of `text`, the body of the `run`th
    /// mutant, which the rule admits, under `seam`, the text of the seam's
    /// document where the mutant changes it; None where no second checker
    /// judges it.
    fn mutant_specified(
        &self,
        _text: &str,
        _seam: Option<&str>,
        _run: usize,
    ) -> Result<Option<MutantSpecified>, FormalError> {
        Ok(None)
    }
}

/// A Rust implementation, judged by Kani in its copy of the tree, and
/// by Verus beside it where its seam is pure (the amendment in order step 7).
struct RustProver<'a> {
    root: &'a Path,
    kani: &'a Kani,
    pin: &'a KaniPin,
    /// The pinned Verus, admitted where an implementation of a pure seam is
    /// declared.
    verus: Option<&'a Verus>,
    /// Where each specification Verus verifies and its output are kept.
    verus_logs: &'a Path,
    /// The writer a discharge kept in `store` names.
    generator: &'static str,
    store: Option<&'a Store>,
    checker: Checker,
    implementation: &'a Implementation,
    krate: &'a str,
    ty: &'a str,
    reading: crate::SeamReading,
    account: &'a Account,
    staged: Staged,
    harnesses: Vec<(String, String)>,
}

impl RustProver<'_> {
    /// The Verus specification of `text`, a text of the body's file, as the
    /// generator writes it of the seam (the amendment in order step 7), the
    /// seam's document read as `seam` where it is given; or why none is
    /// written.
    fn specification(&self, text: &str, seam: Option<&str>) -> Result<String, Unwritten> {
        let implementation = self.implementation;
        let module = module_path(self.krate, &implementation.file).unwrap_or_default();
        let body = seam_rule::Body {
            file: &implementation.file,
            module: &module,
            type_spelling: self.ty,
        };
        let operations =
            seam_verus::operations(text, &body, &self.reading.names).map_err(Unwritten::Body)?;
        let target = VerusTarget {
            body: self.ty.to_string(),
            operations,
        };
        match crate::seam_verus_file_as(
            &self.root.join(&implementation.seam),
            seam,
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
    fn verus(&self) -> Result<&Verus, FormalError> {
        self.verus.ok_or_else(|| FormalError::ToolUnavailable {
            tool: "Verus".to_string(),
            detail: format!(
                "{} is of a pure seam, whose specification Verus verifies, and no Verus was admitted",
                self.implementation.label()
            ),
        })
    }

    /// Run Verus on `specification` for the `run`th run (0 for the body as
    /// it stands, `n` for its `n`th mutant), the specification and Verus's
    /// output kept whole; Verus is not run of a specification that would take
    /// something on trust.
    fn run_verus(&self, run: usize, specification: &str) -> Result<VerusRun, FormalError> {
        let verus = self.verus()?;
        let (kept_specification, log) =
            seam_verus::kept_paths(self.verus_logs, self.implementation, self.ty, run);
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
}

impl Prover for RustProver<'_> {
    fn checker(&self) -> &Checker {
        &self.checker
    }

    fn harnesses(&self) -> &[(String, String)] {
        &self.harnesses
    }

    fn unbuilt(&self) -> &'static str {
        "the crate does not expand, so the rule reads nothing of the body"
    }

    fn unproved(&self) -> &'static str {
        "the crate with its harness does not compile"
    }

    /// Write `text` as the body's file, expand the crate and read the body
    /// against the rule; where it admits the body, write its harness from
    /// `seam` where it is given, and from the seam's document otherwise.
    fn read(&self, text: &str, seam: Option<&str>) -> Result<(Read, String), FormalError> {
        let staged = &self.staged;
        let implementation = self.implementation;
        let reading = &self.reading;
        let written = format!("{text}{}", harness_line(&staged.harness));
        std::fs::write(&staged.body, written).map_err(|e| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!("cannot write {}: {e}", staged.body.display()),
        })?;
        let expansion = self
            .kani
            .expand(&staged.given, &staged.crate_dir, &staged.target)?;
        let Some(expanded) = expansion.expanded else {
            return Ok((
                Read::Unbuilt(expansion.messages.clone()),
                expansion.messages,
            ));
        };
        let module = module_path(self.krate, &implementation.file).unwrap_or_default();
        let body = seam_rule::Body {
            file: &implementation.file,
            module: &module,
            type_spelling: self.ty,
        };
        let admitted = match seam_rule::judge(&expanded, text, &body, &reading.names) {
            Err(refusals) => return Ok((Read::Refused(refusals), expansion.messages)),
            Ok(admitted) => admitted,
        };
        let target = HarnessTarget {
            interface: implementation.interface.clone(),
            body: self.ty.to_string(),
            fields: admitted.fields,
            body_loop_bound: admitted.loop_bound,
        };
        let harness = match crate::seam_harness_file_as(
            &self.root.join(&implementation.seam),
            seam,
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

    fn prove(&self) -> Result<(Option<kani::Reading>, String), FormalError> {
        let filter = format!("{HARNESS_MODULE}::");
        let staged = &self.staged;
        let (proved, output) =
            self.kani
                .prove(&staged.given, &staged.crate_dir, &staged.target, &filter)?;
        Ok((proved.built().then_some(proved), output))
    }

    fn discharge_key(&self, harness: &str) -> Key {
        key_of(
            self.pin,
            self.implementation,
            &self.reading,
            &placeless(harness, &[self.staged.dir.path(), self.root]),
            self.account,
        )
    }

    fn specify(
        &self,
        source: &str,
        outcome: &mut Outcome,
        report: &mut Report<'_>,
    ) -> Result<(), FormalError> {
        if !self.reading.pure {
            return Ok(());
        }
        let label = self.implementation.label();
        let verus = self.verus()?;
        let specification = match self.specification(source, None) {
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
        let key = seam_verus::key_of(
            &verus.pin,
            self.implementation,
            self.krate,
            self.ty,
            &self.reading,
            &specification,
        );
        if self
            .store
            .and_then(|store| store.get(&key, Discharger::Verus))
            .is_some()
        {
            (report.out)(&format!("ok   {label}: specified (cached)"));
            return Ok(());
        }
        outcome.runs += 1;
        let ran = self.run_verus(0, &specification)?;
        let wrong = if ran.trusted.is_empty() {
            seam_verus::specified(&ran.output, ran.status, self.reading.names.operations.len())
        } else {
            Some(format!("taken on trust: {}", ran.trusted.join("; ")))
        };
        match wrong {
            None => {
                (report.out)(&format!("ok   {label}: specified"));
                if let Some(store) = self.store {
                    let record = seam_verus::record_of(
                        self.generator,
                        &key,
                        &verus.pin,
                        &label,
                        &self.reading.names.operations,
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

    fn mutant_specified(
        &self,
        text: &str,
        seam: Option<&str>,
        run: usize,
    ) -> Result<Option<MutantSpecified>, FormalError> {
        if !self.reading.pure {
            return Ok(None);
        }
        let specification = match self.specification(text, seam) {
            Ok(specification) => specification,
            Err(Unwritten::Body(refusals)) => {
                return Ok(Some(MutantSpecified::Refused(format!(
                    "by the specification: {}",
                    refusals.first().map_or("", String::as_str)
                ))))
            }
            Err(Unwritten::Seam(why)) => return Ok(Some(MutantSpecified::Unwritten(why))),
        };
        let ran = self.run_verus(run, &specification)?;
        if !ran.trusted.is_empty() {
            return Ok(Some(MutantSpecified::Held(format!(
                "taken on trust: {}",
                ran.trusted.join("; ")
            ))));
        }
        Ok(Some(match super::proofs::mutant_judged(&ran.output) {
            None => MutantSpecified::Refused("by the specification".to_string()),
            Some(why) => {
                MutantSpecified::Held(format!("{why} (the whole output: {})", ran.log.display()))
            }
        }))
    }
}

/// A C11 implementation, judged by CBMC (the amendment of order step 4) in its
/// copy of the tree, the harness beside the copy and including the body's.
struct C11Prover<'a> {
    root: &'a Path,
    cbmc: &'a Cbmc,
    pin: &'a CbmcPin,
    checker: Checker,
    implementation: &'a Implementation,
    prefix: &'a str,
    sources: &'a [String],
    include: &'a [String],
    reading: crate::SeamC11Reading,
    account: &'a Account,
    dir: WorkDir,
    /// What each run of a tool beside the copy is given.
    given: Surroundings,
    /// The copy of the tree.
    tree: PathBuf,
    /// The copy of the body's file.
    body: PathBuf,
    /// The harness of the seam's document as the tree holds it, or why it
    /// could not be written.
    harness: Result<C11Harness, String>,
    /// The harness the last read wrote, which a proof runs.
    written: RefCell<Option<C11Harness>>,
    harness_file: PathBuf,
    /// The goto program of the properties, and that of the covers.
    properties: PathBuf,
    covers: PathBuf,
    harnesses: Vec<(String, String)>,
}

impl C11Prover<'_> {
    /// The files `goto-cc` compiles: the harness, which includes the body, and
    /// the other files the implementation names.
    fn sources(&self) -> Vec<PathBuf> {
        std::iter::once(self.harness_file.clone())
            .chain(self.sources.iter().map(|source| self.tree.join(source)))
            .collect()
    }

    /// The directories a header is searched in: the body's own, then each the
    /// implementation names.
    fn include(&self) -> Vec<PathBuf> {
        Path::new(&self.implementation.file)
            .parent()
            .map(|dir| self.tree.join(dir))
            .into_iter()
            .chain(self.include.iter().map(|dir| self.tree.join(dir)))
            .collect()
    }
}

/// The refusal of a working directory that cannot be written.
fn unwritten(path: &Path, e: std::io::Error) -> FormalError {
    FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!("cannot write {}: {e}", path.display()),
    }
}

impl Prover for C11Prover<'_> {
    fn checker(&self) -> &Checker {
        &self.checker
    }

    fn harnesses(&self) -> &[(String, String)] {
        &self.harnesses
    }

    fn unbuilt(&self) -> &'static str {
        "the body does not compile with its harness, so the rule reads nothing of it"
    }

    fn unproved(&self) -> &'static str {
        "the body with its harness does not compile"
    }

    /// Write `text` as the copy of the body and its harness, from `seam`
    /// where it is given and from the seam's document otherwise, compile them,
    /// and read the goto program against the rule; where it admits the body,
    /// compile the program of the covers too.
    fn read(&self, text: &str, seam: Option<&str>) -> Result<(Read, String), FormalError> {
        let harness = match seam {
            None => self.harness.clone(),
            Some(seam) => match crate::seam_c11_harness_file_as(
                &self.root.join(&self.implementation.seam),
                Some(seam),
                &[],
                &crate::ForgeCompileOptions::default(),
                &C11HarnessTarget {
                    interface: self.tree.join(&self.implementation.interface),
                    body: self.body.clone(),
                },
            ) {
                Ok(Some(harness)) => Ok(harness),
                Ok(None) => Err(format!("{} is no seam", self.implementation.seam)),
                Err(err) => Err(err.to_string()),
            },
        };
        *self.written.borrow_mut() = None;
        let harness = match harness {
            Ok(harness) => harness,
            Err(why) => return Ok((Read::Admitted(Err(why)), String::new())),
        };
        std::fs::write(&self.harness_file, &harness.text)
            .map_err(|e| unwritten(&self.harness_file, e))?;
        std::fs::write(&self.body, text).map_err(|e| unwritten(&self.body, e))?;
        let sources = self.sources();
        let include = self.include();
        let given = &self.given;
        let compiled = self
            .cbmc
            .compile(given, &sources, &include, &[], &self.properties)?;
        if !compiled.built {
            return Ok((Read::Unbuilt(compiled.messages.clone()), compiled.messages));
        }
        let printed = match self.cbmc.show(given, &self.properties)? {
            Ok(printed) => printed,
            Err(said) => {
                return Err(FormalError::ToolUnavailable {
                    tool: "goto-instrument".to_string(),
                    detail: format!(
                        "printed no goto program of {}: {}",
                        self.implementation.file,
                        said.trim()
                    ),
                })
            }
        };
        let files: Vec<(PathBuf, String)> =
            std::iter::once((self.body.clone(), self.implementation.file.clone()))
                .chain(
                    self.sources
                        .iter()
                        .map(|source| (self.tree.join(source), source.clone())),
                )
                .collect();
        let refusals = seam_rule_c11::judge(&printed, &files, &self.reading.names);
        if !refusals.is_empty() {
            return Ok((Read::Refused(refusals), compiled.messages));
        }
        let covered = self.cbmc.compile(
            given,
            &sources,
            &include,
            &[cbmc::COVERS_DEFINE],
            &self.covers,
        )?;
        if !covered.built {
            return Ok((Read::Unbuilt(covered.messages.clone()), covered.messages));
        }
        let harness_text = harness.text.clone();
        *self.written.borrow_mut() = Some(harness);
        Ok((Read::Admitted(Ok(harness_text)), compiled.messages))
    }

    fn prove(&self) -> Result<(Option<kani::Reading>, String), FormalError> {
        let written = self.written.borrow();
        let Some(harness) = written.as_ref() else {
            return Ok((None, String::new()));
        };
        let mut reading = kani::Reading::default();
        let mut output = String::new();
        for function in &harness.functions {
            let (proved, printed) = self.cbmc.prove(
                &self.given,
                &self.properties,
                &self.covers,
                &function.function,
                harness.unwind,
                &function.covers,
            )?;
            output.push_str(&format!("== {}\n{printed}\n", function.function));
            reading.harnesses.insert(function.function.clone(), proved);
        }
        Ok((Some(reading), output))
    }

    /// The key of a discharge of a C11 body (the amendment of order step 4):
    /// the pinned CBMC, this reader and the rule, the implementation as
    /// declared, the limits it is built with where it names any, the seam's
    /// documents, its harness, and every file a judgement of it reads of the
    /// tree, the ones the body is compiled from among them.
    fn discharge_key(&self, harness: &str) -> Key {
        let implementation = self.implementation;
        let harness = placeless(harness, &[self.dir.path(), self.root]);
        let mut inputs = KeyInputs::of(Discharger::Cbmc)
            .field("tool.version", self.pin.version.as_bytes())
            .field("tool.sha256", self.pin.sha256.as_bytes())
            .field("reader", cbmc::READER.as_bytes())
            .field("rule", seam_rule_c11::RULE_VERSION.to_string().as_bytes())
            .field("lane", C11.as_bytes())
            .field("prefix", self.prefix.as_bytes())
            .field("file", implementation.file.as_bytes())
            .field("interface", implementation.interface.as_bytes())
            .field("sources", self.sources.join("\n").as_bytes())
            .field("include", self.include.join("\n").as_bytes())
            .field("harness", harness.as_bytes());
        if !implementation.limits.is_empty() {
            inputs = inputs.field("limits", implementation.limits.canonical().as_bytes());
        }
        for (name, text) in &self.reading.documents {
            inputs = inputs.field(&format!("document {name}"), text.as_bytes());
        }
        for (path, bytes) in self.account.files() {
            inputs = inputs.field(&format!("built from {path}"), bytes);
        }
        inputs.key()
    }
}

/// A seam as a lane reads it, or why it cannot be read; None where the file
/// is no seam.
type SeamOf<R> = Result<Option<R>, crate::forge::error::Located<crate::forge::error::ForgeError>>;

/// The judge of one manifest's implementations, with the checkers the lanes
/// it holds need.
struct Judge<'a> {
    root: &'a Path,
    /// Where the checkers are, and what a run of one is given.
    tools: &'a Tools,
    /// The packages of a registry the run declares, where it declares its tools.
    archives: &'a Archives,
    kani: Option<(&'a Kani, &'a KaniPin)>,
    cbmc: Option<(&'a Cbmc, &'a CbmcPin)>,
    /// The pinned Verus, admitted where a Rust implementation of a pure seam
    /// is declared (the amendment in order step 7).
    verus: Option<&'a Verus>,
    /// The writer a discharge kept in `store` names ([`Options::generator`]).
    generator: &'static str,
    store: Option<&'a Store>,
    logs: Logs<'a>,
}

/// Where the whole output of each checker's runs is kept.
struct Logs<'a> {
    kani: &'a Path,
    cbmc: &'a Path,
    /// Each specification Verus verifies, and its output.
    verus: &'a Path,
}

impl Judge<'_> {
    /// Keep `output` whole for the `run`th run of `implementation` (0 for
    /// the body as it stands, `n` for its `n`th mutant), and answer where.
    fn keep(
        &self,
        implementation: &Implementation,
        run: usize,
        output: &str,
    ) -> Result<PathBuf, FormalError> {
        let name: String = implementation
            .lane
            .named()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let (logs, checker) = match implementation.lane {
            Lane::Rust { .. } => (self.logs.kani, KANI),
            Lane::C11 { .. } => (self.logs.cbmc, CBMC),
        };
        let kept = match run {
            0 => logs.join(format!("{}.{name}.log", implementation.file)),
            n => logs.join(format!("{}.{name}-{n}.log", implementation.file)),
        };
        super::proofs::keep(&kept, output).map_err(|e| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!(
                "cannot keep the output of {checker} in {}: {e}",
                kept.display()
            ),
        })?;
        Ok(kept)
    }

    /// The seam of `implementation` as `read` reads it, and the text of its
    /// body; None where either cannot be read, which is refused as a problem
    /// of the declaration.
    fn inputs<R>(
        &self,
        implementation: &Implementation,
        outcome: &mut Outcome,
        report: &mut Report<'_>,
        read: impl FnOnce(&Path) -> SeamOf<R>,
    ) -> Option<(R, String)> {
        let label = implementation.label();
        let reading = match read(&self.root.join(&implementation.seam)) {
            Ok(Some(reading)) => reading,
            Ok(None) => {
                outcome.refuse(
                    report,
                    format!("{label}: {} is no seam", implementation.seam),
                );
                return None;
            }
            Err(err) => {
                outcome.refuse(report, format!("{label}: {}: {err}", implementation.seam));
                return None;
            }
        };
        match crate::confine::read_to_string(&self.root.join(&implementation.file)) {
            Ok(source) => Some((reading, source)),
            Err(e) => {
                outcome.refuse(
                    report,
                    format!("{label}: {}: cannot be read: {e}", implementation.file),
                );
                None
            }
        }
    }

    /// Judge one implementation in its lane.
    fn implementation(
        &self,
        judged: &Judged,
        outcome: &mut Outcome,
        report: &mut Report<'_>,
    ) -> Result<(), FormalError> {
        let implementation = &judged.implementation;
        let account = &judged.account;
        // The seam, its harness and every mutant's are read under the limits
        // the deployment builds it with, for the whole of its judgement.
        let _limits = crate::limits::scope(&implementation.limits);
        let options = crate::ForgeCompileOptions::default();
        match &implementation.lane {
            Lane::Rust { krate, ty } => {
                let Some((kani, pin)) = self.kani else {
                    return Err(unadmitted(KANI));
                };
                let Some((mut reading, source)) =
                    self.inputs(implementation, outcome, report, |seam| {
                        crate::seam_reading_file(seam, &[], &options)
                    })
                else {
                    return Ok(());
                };
                reading.documents = from_root(reading.documents, self.root);
                let prover = RustProver {
                    root: self.root,
                    kani,
                    pin,
                    verus: self.verus,
                    verus_logs: self.logs.verus,
                    generator: self.generator,
                    store: self.store,
                    checker: Checker::kani(pin),
                    implementation,
                    krate,
                    ty,
                    harnesses: harnesses_of(&reading.names),
                    reading,
                    account,
                    staged: staged(self.tools, self.archives, implementation, account, krate)?,
                };
                self.judge(implementation, &prover, &source, outcome, report)
            }
            Lane::C11 {
                prefix,
                sources,
                include,
            } => {
                let Some((cbmc, pin)) = self.cbmc else {
                    return Err(unadmitted(CBMC));
                };
                let Some((mut reading, source)) =
                    self.inputs(implementation, outcome, report, |seam| {
                        crate::seam_c11_reading_file(seam, &[], &options)
                    })
                else {
                    return Ok(());
                };
                if &reading.names.prefix != prefix {
                    outcome.refuse(
                        report,
                        format!(
                            "{}: the prefix {prefix} is not the one of the seam's header, {}",
                            implementation.label(),
                            reading.names.prefix
                        ),
                    );
                    return Ok(());
                }
                reading.documents = from_root(reading.documents, self.root);
                let (dir, tree) = copied("cbmc-seam", implementation, account)?;
                let given = self.tools.surroundings(dir.path())?;
                let body = tree.join(&implementation.file);
                let harness_file = dir.path().join("sce_seam_proof.c");
                let harness = match crate::seam_c11_harness_file(
                    &self.root.join(&implementation.seam),
                    &[],
                    &options,
                    &C11HarnessTarget {
                        interface: tree.join(&implementation.interface),
                        body: body.clone(),
                    },
                ) {
                    Ok(Some(harness)) => Ok(harness),
                    Ok(None) => Err(format!("{} is no seam", implementation.seam)),
                    Err(err) => Err(err.to_string()),
                };
                let harnesses: Vec<(String, String)> = harness
                    .as_ref()
                    .map(|harness| {
                        harness
                            .functions
                            .iter()
                            .map(|f| (f.function.clone(), f.what.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                let prover = C11Prover {
                    root: self.root,
                    cbmc,
                    pin,
                    checker: Checker::cbmc(pin),
                    implementation,
                    prefix,
                    sources,
                    include,
                    reading,
                    properties: dir.path().join("properties.goto"),
                    covers: dir.path().join("covers.goto"),
                    account,
                    dir,
                    given,
                    tree,
                    body,
                    harness,
                    written: RefCell::new(None),
                    harness_file,
                    harnesses,
                };
                self.judge(implementation, &prover, &source, outcome, report)
            }
        }
    }

    /// Judge one implementation by its lane's `prover`: the body as the tree
    /// holds it, `source`, then each mutant.
    fn judge(
        &self,
        implementation: &Implementation,
        prover: &dyn Prover,
        source: &str,
        outcome: &mut Outcome,
        report: &mut Report<'_>,
    ) -> Result<(), FormalError> {
        let label = implementation.label();
        let checker = prover.checker();
        let harnesses = prover.harnesses();

        outcome.runs += 1;
        let step = format!("{label}: the body read against the rule");
        let at = started(report, &step);
        let (read, messages) = prover.read(source, None)?;
        ended(report, &step, at);
        let harness = match read {
            Read::Unbuilt(messages) => {
                let kept = self.keep(implementation, 0, &messages)?;
                let refusal = format!(
                    "{}: {}: the rule: {} (the whole output: {})",
                    implementation.file,
                    implementation.lane.named(),
                    prover.unbuilt(),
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

        let key = prover.discharge_key(&harness);
        let cached = self
            .store
            .and_then(|store| store.get(&key, checker.discharger));
        if cached.is_some() {
            for (what, _) in harnesses {
                (report.out)(&format!("ok   {label}: {what} (cached)"));
            }
            (report.out)(&format!("ok   {label}: covered (cached)"));
        } else {
            let step = format!("{label}: the proof of the body by {}", checker.name);
            let at = started(report, &step);
            let (proved, output) = prover.prove()?;
            ended(report, &step, at);
            let kept = self.keep(implementation, 0, &format!("{messages}\n{output}"))?;
            let judged = match &proved {
                Some(proved) => verdicts(proved, harnesses, checker),
                None => vec![(
                    "built".to_string(),
                    Some(format!(
                        "{} built nothing: {}",
                        checker.name,
                        prover.unproved()
                    )),
                )],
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
            if let (true, Some(store), Some(proved)) = (held, self.store, &proved) {
                let record = record_of(
                    self.generator,
                    &key,
                    checker,
                    &label,
                    proved,
                    harnesses,
                    &output,
                );
                if let Err(problem) = store.put(&record) {
                    (report.detail)(&format!("the discharge cache was not written: {problem}"));
                }
            }
        }
        let step = format!("{label}: the specification of the body");
        let at = started(report, &step);
        prover.specify(source, outcome, report)?;
        ended(report, &step, at);

        for (n, mutant) in implementation.mutants.iter().enumerate() {
            outcome.runs += 1;
            let run = n + 1;
            let what = format!("{label}: refused: {}", mutant.breaks);
            let step = format!("{label}: mutant \"{}\"", mutant.breaks);
            let at = started(report, &step);
            'mutant: {
                // A mutant made `in` the seam's document changes the frame the
                // body is proved against, and leaves the body as the tree holds it.
                let (text, seam) = match &mutant.within {
                    None => (source.replacen(&mutant.from, &mutant.to, 1), None),
                    Some(_) => {
                        let path = self.root.join(&implementation.seam);
                        match crate::confine::read_to_string(&path) {
                            Ok(held) => (
                                source.to_string(),
                                Some(held.replacen(&mutant.from, &mutant.to, 1)),
                            ),
                            Err(e) => {
                                outcome.refuse(
                                    report,
                                    format!(
                                        "{label}: mutant \"{}\": cannot read {}: {e}",
                                        mutant.breaks,
                                        path.display()
                                    ),
                                );
                                break 'mutant;
                            }
                        }
                    }
                };
                let (read, messages) = prover.read(&text, seam.as_deref())?;
                let unbuilt = |kept: PathBuf| {
                    format!(
                    "{label}: mutant \"{}\": does not build, so it shows nothing (the whole output: {})",
                    mutant.breaks,
                    kept.display()
                )
                };
                let (by, admitted) = match read {
                    Read::Unbuilt(messages) => {
                        let kept = self.keep(implementation, run, &messages)?;
                        outcome.refuse(report, unbuilt(kept));
                        break 'mutant;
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
                        break 'mutant;
                    }
                    Read::Admitted(Ok(_)) => {
                        let (proved, output) = prover.prove()?;
                        let kept =
                            self.keep(implementation, run, &format!("{messages}\n{output}"))?;
                        let Some(proved) = proved else {
                            outcome.refuse(report, unbuilt(kept));
                            break 'mutant;
                        };
                        (
                            verdicts(&proved, harnesses, checker).into_iter().find_map(
                                |(verdict, why)| why.map(|why| format!("by {verdict}: {why}")),
                            ),
                            true,
                        )
                    }
                };
                // A mutant the rule admits is refused by the lane's second checker
                // too, where it has one: Verus, of a pure seam's Rust body (the
                // amendment in order step 7).
                let specified = if admitted {
                    prover.mutant_specified(&text, seam.as_deref(), run)?
                } else {
                    None
                };
                if specified.is_some() {
                    outcome.runs += 1;
                }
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
                    Some(MutantSpecified::Unwritten(why)) => {
                        outcome.refuse(
                            report,
                            format!(
                            "{label}: mutant \"{}\": its specification cannot be written: {why}",
                            mutant.breaks
                        ),
                        );
                        break 'mutant;
                    }
                    Some(MutantSpecified::Refused(by)) => refused_by.push(by),
                    Some(MutantSpecified::Held(why)) => held.push(format!("specified: {why}")),
                    None => {}
                }
                if held.is_empty() {
                    (report.out)(&format!("ok   {what} ({})", refused_by.join("; ")));
                }
                for why in held {
                    (report.out)(&format!("FAIL {what}: {why}"));
                    outcome.failures.push(format!("{what}: {why}"));
                }
            }
            ended(report, &step, at);
        }
        Ok(())
    }
}

/// The refusal of a run whose checker the judge did not admit, which it admits
/// for every lane the manifest holds.
fn unadmitted(checker: &str) -> FormalError {
    FormalError::ToolUnavailable {
        tool: checker.to_string(),
        detail: "the judge admitted no checker for this lane".to_string(),
    }
}

/// Say on the detail channel that `step` of a judgement starts, as it starts.
/// The verdicts are reported when the judgement ends, and one proof can run
/// for an hour, so a judgement that stalls names the step it stalls in.
fn started(report: &mut Report<'_>, step: &str) -> Instant {
    (report.detail)(&format!("..   {step}: started"));
    Instant::now()
}

/// Say on the detail channel that `step`, started at `at`, has ended, and
/// how long it took.
fn ended(report: &mut Report<'_>, step: &str, at: Instant) {
    (report.detail)(&format!(
        "..   {step}: ended in {:.1} s",
        at.elapsed().as_secs_f64()
    ));
}

/// The last lines of `output`, which a failure's report shows.
fn tail(output: &str) -> String {
    let lines: Vec<&str> = output.lines().collect();
    lines[lines.len().saturating_sub(30)..].join("\n")
}

/// The key of a discharge of `implementation` (the amendment of order step 3,
/// item 10): the pinned Kani and the Rust release it runs on, this reader and
/// the rule, the implementation as declared, the limits it is built with
/// where it names any (the amendment for the first seam written above another,
/// item 4), the seam's documents, its harness, and every file a judgement of
/// it reads of the tree, the ones it is built from among them.
fn key_of(
    pin: &KaniPin,
    implementation: &Implementation,
    reading: &crate::SeamReading,
    harness: &str,
    account: &Account,
) -> Key {
    let (krate, ty) = match &implementation.lane {
        Lane::Rust { krate, ty } => (krate.as_str(), ty.as_str()),
        Lane::C11 { .. } => ("", ""),
    };
    let mut inputs = KeyInputs::of(Discharger::Kani)
        .field("tool.version", pin.version.as_bytes())
        .field("tool.sha256", pin.sha256.as_bytes())
        .field("tool.toolchain", pin.toolchain.as_bytes())
        .field("reader", kani::READER.as_bytes())
        .field("rule", seam_rule::RULE_VERSION.to_string().as_bytes())
        .field("lane", implementation.lane.name().as_bytes())
        .field("crate", krate.as_bytes())
        .field("type", ty.as_bytes())
        .field("file", implementation.file.as_bytes())
        .field("interface", implementation.interface.as_bytes())
        .field("harness", harness.as_bytes());
    if !implementation.limits.is_empty() {
        inputs = inputs.field("limits", implementation.limits.canonical().as_bytes());
    }
    for (name, text) in &reading.documents {
        inputs = inputs.field(&format!("document {name}"), text.as_bytes());
    }
    for (path, bytes) in account.files() {
        inputs = inputs.field(&format!("built from {path}"), bytes);
    }
    inputs.key()
}

/// The record of a discharge, written by the judge of the generator whose
/// sources have the digest `generator`: the harnesses `checker` verified and
/// the covers each satisfied.
fn record_of(
    generator: &str,
    key: &Key,
    checker: &Checker,
    label: &str,
    proved: &kani::Reading,
    harnesses: &[(String, String)],
    output: &str,
) -> Record {
    let covers: Vec<(String, u64)> = harnesses
        .iter()
        .map(|(function, _)| {
            let held = proved
                .harness(&format!("{}{function}", checker.qualifier))
                .and_then(|harness| harness.covers)
                .map_or(0, |(_, held)| held);
            (function.clone(), held)
        })
        .collect();
    let entries: Vec<Value> = covers
        .iter()
        .map(|(function, held)| serde_json::json!({"name": function, "covers": held}))
        .collect();
    Conclusion {
        key,
        discharger: checker.discharger,
        subject: label,
        tool: checker.tool.clone(),
        counts: BTreeMap::from([
            ("harnesses".to_string(), covers.len() as u64),
            (
                "covers".to_string(),
                covers.iter().map(|(_, held)| held).sum(),
            ),
        ]),
        output: output.as_bytes(),
        result: serde_json::json!({ "harnesses": entries }),
    }
    .written_by(generator)
}

/// Say each problem of a declaration `err` refuses, and hand `err` on.
fn undeclared(report: &mut Report<'_>, err: FormalError) -> FormalError {
    if let FormalError::Declaration { problems, .. } = &err {
        for problem in problems {
            (report.out)(&format!("FAIL {problem}"));
        }
    }
    err
}

/// Judge every implementation `manifest_path` declares, over the tree at the
/// root `options` names. Each verdict's line goes to `report` as it is reached.
/// A checker is admitted for each lane the manifest holds an implementation in,
/// and only for it: a manifest of Rust bodies alone needs no CBMC, one of C11
/// bodies alone no Kani, and Verus is admitted only where a Rust body is of a
/// pure seam. A run whose bodies are judged apart (`Options::apart`) judges the
/// declaration and the premises, admits no tool, and reads the files of the
/// declaration's unit and no other. A run of one part (`Options::shard`) judges
/// the declaration and the premises whole and the bodies of that part alone, and
/// asks for the checkers of those.
pub fn check(
    manifest_path: &Path,
    options: &Options<'_>,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let shown = manifest_path.display().to_string();
    let root = rooted(manifest_path, options.root)?;
    let opened = Opened::read(manifest_path, &root, options.include_dirs)
        .map_err(|err| undeclared(report, err))?;
    let mut implementations = if options.apart.is_empty() {
        opened
            .judged(manifest_path, &root)
            .map_err(|err| undeclared(report, err))?
    } else {
        let problems = opened.apart_problems(options.apart);
        if !problems.is_empty() {
            return Err(undeclared(report, undeclarable(manifest_path, problems)));
        }
        Vec::new()
    };
    let mut found = opened.premises.clone();
    found.extend(premises::of_bodies(
        opened.named.iter().map(|named| &named.implementation),
    ));
    let assumptions = premises::assumptions(&opened.manifest);
    let held = premises::held(&found, &assumptions);
    if !held.stale.is_empty() {
        let problems: Vec<String> = held.stale.iter().copied().map(premises::stale).collect();
        for problem in &problems {
            (report.out)(&format!("FAIL {problem}"));
        }
        return Err(FormalError::Declaration {
            manifest: shown,
            problems,
        });
    }
    let mut unassumed: Vec<String> = Vec::new();
    for (premise, reason) in &held.premises {
        match reason {
            Some(reason) => (report.out)(&format!(
                "--   an assumed premise: {premise}; assumed: {reason}"
            )),
            None => {
                (report.out)(&format!("--   an unjudged premise: {premise}"));
                unassumed.push(premise.to_string());
            }
        }
    }
    if options.refuse_premises && !unassumed.is_empty() {
        (report.out)(&format!(
            "FAIL {} premise(s) no seam judges and no assumption names",
            unassumed.len()
        ));
        return Err(FormalError::PremiseUnjudged {
            manifest: shown,
            premises: unassumed,
        });
    }
    if !options.apart.is_empty() {
        (report.out)(&format!(
            "the declaration holds; {} implementation(s) are judged apart",
            opened.named.len()
        ));
        return Ok(());
    }
    let as_declared = match options.shard {
        None => AS_DECLARED.to_string(),
        Some((index, count)) => {
            let part = shard_units(&opened.manifest, count)
                .and_then(|plan| shards::part(plan, (index, count)))
                .map_err(|problem| undeclarable(manifest_path, vec![problem]))?;
            let declared = implementations.len();
            implementations.retain(|judged| part.contains(&judged.implementation.unit()));
            (report.out)(&format!(
                "shard {index} of {count}, {} of {declared} implementation(s)",
                implementations.len()
            ));
            format!("every implementation of shard {index} of {count} is as declared")
        }
    };
    if implementations.is_empty() {
        (report.out)(&as_declared);
        return Ok(());
    }
    let tools = match options.tools {
        Some(root) => Tools::declared(root)?,
        None => Tools::of_the_account()?,
    };
    let archives = Archives::declared(options.crates);
    if tools.are_declared() {
        archives.hold(
            implementations
                .iter()
                .flat_map(|judged| judged.account.packages()),
        )?;
    }
    let pins = toolchain::pinned();
    let in_lane = |rust: bool| {
        implementations
            .iter()
            .any(|judged| matches!(judged.implementation.lane, Lane::Rust { .. }) == rust)
    };
    let kani = if in_lane(true) {
        let kani = Kani::admitted(&tools, &pins.kani, options.megabytes)?;
        (report.out)(&format!(
            "kani {} on Rust {}: {} megabytes of data for each process",
            pins.kani.version, pins.kani.toolchain, options.megabytes
        ));
        Some(kani)
    } else {
        None
    };
    let cbmc = if in_lane(false) {
        let cbmc = Cbmc::admitted(&tools, &pins.cbmc, options.megabytes)?;
        (report.out)(&format!(
            "cbmc {}: {} megabytes of data for each process",
            pins.cbmc.version, options.megabytes
        ));
        Some(cbmc)
    } else {
        None
    };
    // Verus is admitted where a Rust implementation is of a pure seam (the
    // amendment in order step 7).
    let verus = if implementations.iter().any(|judged| judged.pure) {
        let verus = Verus::admitted(&tools)?;
        (report.out)(&format!(
            "verus {} on Rust {}",
            verus.pin.version, verus.pin.toolchain
        ));
        Some(verus)
    } else {
        None
    };
    let store = if tools.are_declared() {
        (report.detail)(
            "the discharge cache is not used: it is no input of a run that declares its tools",
        );
        None
    } else {
        match Store::local() {
            Ok(store) => Some(store),
            Err(err) => {
                (report.detail)(&format!("the discharge cache is not used: {err}"));
                None
            }
        }
    };
    let target = std::env::var_os("CARGO_TARGET_DIR");
    let kani_logs = super::log_dir_of(&root, target.as_deref(), "kani");
    let cbmc_logs = super::log_dir_of(&root, target.as_deref(), "cbmc");
    let verus_logs = super::log_dir_of(&root, target.as_deref(), "verus");
    let judge = Judge {
        root: &root,
        tools: &tools,
        archives: &archives,
        kani: kani.as_ref().map(|kani| (kani, &pins.kani)),
        cbmc: cbmc.as_ref().map(|cbmc| (cbmc, &pins.cbmc)),
        verus: verus.as_ref(),
        generator: options.generator,
        store: store.as_ref(),
        logs: Logs {
            kani: &kani_logs,
            cbmc: &cbmc_logs,
            verus: &verus_logs,
        },
    };
    let mut outcome = Outcome::default();
    for judged in &implementations {
        let (ended, reads) =
            crate::query::reads_of(|| judge.implementation(judged, &mut outcome, report));
        ended?;
        for path in inputs::undeclared(&root, &reads, &judged.account) {
            outcome.refuse(
                report,
                format!(
                    "{}: its judgement read {path}, which its unit does not name",
                    judged.implementation.label()
                ),
            );
        }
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
    (report.out)(&as_declared);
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
    /// A C11 body of [`SEAM`], whose header [`Fixture::generate_header`] writes.
    const C_BODY: &str =
        "#include \"link_tx.h\"\n\nvoid link_tx_tx(void) { send(staged, length); }\n";
    const C_NAME: &str = "cbody/link_tx.c of seams/link_tx.scxml";
    /// The seam's header [`c11_example`]'s body compiles against.
    const HEADER: &str = "cbody/generated/link_tx.h";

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
            "../../../../../schemas/sce-formal-seams.v1.schema.json"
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

    /// A manifest of one C11 body the declaration admits of [`Fixture`]'s tree.
    fn c11_example() -> Value {
        json!({"v": 1, "implementations": [{
            "seam": "seams/link_tx.scxml",
            "lane": "c11",
            "prefix": "link_tx",
            "file": "cbody/link_tx.c",
            "interface": HEADER,
            "include": ["cbody/generated"],
            "mutants": [{
                "breaks": "the frame is sent, not the copy",
                "from": "send(staged, length)",
                "to": "send(frame, length)"
            }]
        }]})
    }

    /// A work tree of one seam, one crate holding a body of it and one C11
    /// body of it.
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
            fixture.put("cbody/link_tx.c", C_BODY);
            fixture.generate_header(&Limits::none());
            fixture
        }

        /// Write the interface the body compiles against as `generate` heads
        /// the unit of the seam under `limits`: the digest of the seam's input
        /// closure with them folded in.
        fn generate_interface(&self, limits: &Limits) {
            self.generate(INTERFACE, "pub trait LinkTx {}\n", limits);
        }

        /// Write the seam's C11 header as `generate` heads it under `limits`.
        fn generate_header(&self, limits: &Limits) {
            self.generate(HEADER, "void link_tx_tx(void);\n", limits);
        }

        /// Write `text` at `name` headed as `generate` heads a unit of the
        /// seam under `limits`.
        fn generate(&self, name: &str, text: &str, limits: &Limits) {
            self.generate_of("seams/link_tx.scxml", name, text, limits);
        }

        /// Write `text` at `name` headed as `generate` heads a unit of the
        /// seam at `seam` under `limits`.
        fn generate_of(&self, seam: &str, name: &str, text: &str, limits: &Limits) {
            let _limits = crate::limits::scope(limits);
            let seam = self.root().join(seam);
            let closure =
                drift::InputClosure::of(&[seam.as_path()], drift::ClosureOptions::default())
                    .expect("the seam's input closure");
            let unit =
                drift::prepend_or_replace_header(text, &drift::DriftHeader::of(&closure), "//");
            self.put(name, &unit);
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
        let mut assuming = naming.clone();
        assuming["assumed"] = json!([
            {"statechart": "charts/acting.scxml", "act": "notify", "reason": "the host logs it"},
            {"statechart": "charts/acting.scxml", "invocation": "x-app-host", "reason": "r"},
            {"statechart": "charts/acting.scxml", "seam": "charts/stock.scxml", "reason": "r"}
        ]);
        assert_eq!(
            fixture.declared(&assuming),
            Vec::<String>::new(),
            "the declaration admits a manifest that takes a premise of each kind on trust"
        );
        assert!(
            validator.validate(&assuming).is_ok(),
            "the schema admits a manifest that takes a premise of each kind on trust"
        );
        let mut bodied = c11_example();
        bodied["assumed"] = json!([{"body": "cbody/link_tx.c", "reason": "one thread calls it"}]);
        assert_eq!(
            fixture.declared(&bodied),
            Vec::<String>::new(),
            "the declaration admits a manifest that takes a C11 body's premise on trust"
        );
        assert!(
            validator.validate(&bodied).is_ok(),
            "the schema admits a manifest that takes a C11 body's premise on trust"
        );
        // Before the interface is generated at other limits below: the mutant is
        // declared of the manifest with no limit, whose interface the tree holds.
        let mut framed = example();
        framed["implementations"][0]["mutants"][0] = json!({
            "breaks": "the seam is renamed",
            "in": "seams/link_tx.scxml",
            "from": "name=\"link_tx\"",
            "to": "name=\"link_rx\""
        });
        assert_eq!(
            fixture.declared(&framed),
            Vec::<String>::new(),
            "the declaration admits a mutant made in the seam"
        );
        assert!(
            validator.validate(&framed).is_ok(),
            "the schema admits a mutant made in the seam"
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
        let cases: [Mutation; 31] = [
            ("assumed that is no list", |v| {
                v["assumed"] = json!({"act": "notify"})
            }),
            (
                "an assumption that gives no reason",
                |v| v["assumed"] = json!([{"statechart": "charts/acting.scxml", "act": "notify"}]),
            ),
            (
                "an assumption of a blank reason",
                |v| {
                    v["assumed"] = json!([{"statechart": "charts/acting.scxml", "act": "notify", "reason": " "}])
                },
            ),
            ("an assumption that names two premises", |v| {
                v["assumed"] = json!([{
                    "statechart": "charts/acting.scxml",
                    "act": "notify",
                    "invocation": "x-app-host",
                    "reason": "r"
                }])
            }),
            (
                "an assumption that names no premise",
                |v| v["assumed"] = json!([{"statechart": "charts/acting.scxml", "reason": "r"}]),
            ),
            ("an act of no statechart", |v| {
                v["assumed"] = json!([{"act": "notify", "reason": "r"}])
            }),
            ("a body of a statechart", |v| {
                v["assumed"] = json!([{
                    "statechart": "charts/acting.scxml",
                    "body": "cbody/link_tx.c",
                    "reason": "r"
                }])
            }),
            (
                "an assumption of an unknown key",
                |v| v["assumed"] = json!([{"body": "cbody/link_tx.c", "reason": "r", "why": "r"}]),
            ),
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
            ("a C11 lane of a Rust body's keys", |v| {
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
            ("a mutant made in no file", |v| {
                v["implementations"][0]["mutants"][0]["in"] = json!("")
            }),
            ("a mutant made in a number", |v| {
                v["implementations"][0]["mutants"][0]["in"] = json!(3)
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
            ("a weight of nothing", |v| {
                v["implementations"][0]["weight"] = json!(0)
            }),
            ("a weight that is a text", |v| {
                v["implementations"][0]["weight"] = json!("90")
            }),
            ("a weight past 32 bits", |v| {
                v["implementations"][0]["weight"] = json!(4_294_967_296_u64)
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
            [
                "bodies/src/link_tx_bodies.rs of seams/link_tx.scxml: missing key prefix",
                "bodies/src/link_tx_bodies.rs of seams/link_tx.scxml: unknown key crate",
                "bodies/src/link_tx_bodies.rs of seams/link_tx.scxml: unknown key type",
                "bodies/src/link_tx_bodies.rs of seams/link_tx.scxml: bodies/src/link_tx_bodies.rs \
                 is no C file (.c)",
                "bodies/src/link_tx_bodies.rs of seams/link_tx.scxml: crate::generated::link_tx \
                 is no C header (.h), the seam's header the body compiles against",
            ]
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
        for (change, given) in [
            (
                (|v| v["implementations"][0]["weight"] = json!(0)) as fn(&mut Value),
                "0",
            ),
            (
                |v| v["implementations"][0]["weight"] = json!("90"),
                "\"90\"",
            ),
            (
                |v| v["implementations"][0]["weight"] = json!(4_294_967_296_u64),
                "4294967296",
            ),
        ] {
            assert_eq!(
                refused(change),
                [format!(
                    "{NAME}: weight is {given}, and what it holds is a positive whole number that \
                     fits 32 bits"
                )]
            );
        }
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

    /// Turns red if a mutant `in` the seam is read in another file than the
    /// seam's document, or one made in another file than the body or its seam
    /// is let through: a frame changed in the seam is what shows that a world
    /// generated to change a field its call does not list is refused.
    #[test]
    fn a_mutant_in_the_seam_is_found_in_the_seam_s_document() {
        let fixture = Fixture::new();
        let declared = |mutant: Value| {
            let mut manifest = example();
            manifest["implementations"][0]["mutants"] = json!([mutant]);
            fixture.declared(&manifest)
        };
        assert_eq!(
            declared(json!({
                "breaks": "the seam is renamed",
                "in": "seams/link_tx.scxml",
                "from": "name=\"link_tx\"",
                "to": "name=\"link_rx\""
            })),
            Vec::<String>::new(),
            "a mutant whose text is once in the seam's document is admitted"
        );
        assert_eq!(
            declared(json!({
                "breaks": "the frame is sent, not the copy",
                "in": "seams/link_tx.scxml",
                "from": "staged.as_slice()",
                "to": "frame.as_slice()"
            })),
            [format!(
                "{NAME}: mutant \"the frame is sent, not the copy\": its text is there 0 times"
            )],
            "a mutant in the seam is looked for in the seam's document, not in the body"
        );
        assert_eq!(
            declared(json!({
                "breaks": "the frame is sent, not the copy",
                "in": "bodies/src/link_tx_bodies.rs",
                "from": "staged.as_slice()",
                "to": "frame.as_slice()"
            })),
            [format!(
                "{NAME}: mutant \"the frame is sent, not the copy\": is made in \
                 bodies/src/link_tx_bodies.rs, which is not the seam seams/link_tx.scxml the body \
                 is held to"
            )]
        );
        assert_eq!(
            declared(json!({
                "breaks": "the seam is renamed",
                "in": 3,
                "from": "name=\"link_tx\"",
                "to": "name=\"link_rx\""
            })),
            [format!(
                "{NAME}: a mutant has the keys [\"breaks\", \"from\", \"in\", \"to\"]"
            )]
        );
        let manifest = parse(
            &json!({"v": 1, "implementations": [{
                "seam": "seams/link_tx.scxml",
                "lane": "rust",
                "crate": "bodies",
                "type": "CopyingLinkTx",
                "file": "bodies/src/link_tx_bodies.rs",
                "interface": "crate::generated::link_tx",
                "mutants": [
                    {"breaks": "a", "from": "b", "to": "c"},
                    {"breaks": "d", "in": "seams/link_tx.scxml", "from": "e", "to": "f"}
                ]
            }]})
            .to_string(),
        )
        .expect("a manifest");
        let mutants = &implementations_of(&manifest)[0].mutants;
        assert_eq!(mutants[0].within, None);
        assert_eq!(mutants[1].within.as_deref(), Some("seams/link_tx.scxml"));
    }

    /// What each premise says, in their order.
    fn texts(premises: Vec<Premise>) -> Vec<String> {
        premises.iter().map(ToString::to_string).collect()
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
            unjudged_premises(fixture.root(), &charts, &[], &[])
                .map(texts)
                .expect("both statecharts are read"),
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
            lane: Lane::Rust {
                krate: "bodies".to_string(),
                ty: "Stock".to_string(),
            },
            file: "bodies/src/stock.rs".to_string(),
            interface: "crate::generated::stock".to_string(),
            mutants: Vec::new(),
            limits: Limits::none(),
            weight: 1,
        };
        assert_eq!(
            unjudged_premises(
                fixture.root(),
                &["charts/caller.scxml".to_string()],
                &[implemented],
                &[]
            )
            .map(texts)
            .expect("the statechart is read"),
            Vec::<String>::new(),
            "a seam an implementation is declared of, and an act through it, are no premise"
        );
        assert_eq!(
            unjudged_premises(
                fixture.root(),
                &["charts/missing.scxml".to_string()],
                &[],
                &[]
            )
            .map_err(|problems| problems.len()),
            Err(1),
            "a statechart that cannot be read is a problem of the declaration"
        );
    }

    /// A statechart whose one state splices a fragment by name.
    const SPLICING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       xmlns:xi="http://www.w3.org/2001/XInclude"
       version="1.0" initial="waiting" name="splicing">
  <state id="waiting">
    <xi:include href="acts.fragment.xml"/>
  </state>
</scxml>
"#;

    /// The fragment [`SPLICING`] splices: an act of the host's own.
    const SPLICED_ACT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<wrap xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext">
  <onentry>
    <sce:action name="notify" effect="notice"/>
  </onentry>
</wrap>
"#;

    /// docs/adr/0156, the amendment "a lift is a choice made as a turn
    /// opens", "A document is read as its build reads it": the judge of
    /// seams reads a statechart with the directories its build searches a
    /// fragment in, so an act a fragment holds is a premise.
    /// Turns red if `unjudged_premises` reads with a parser that searches
    /// none (the statechart is then a problem of the declaration under the
    /// directory too), or if a directory is searched that was not given.
    #[test]
    fn a_premise_a_spliced_fragment_holds_is_listed_where_the_build_searches_it() {
        let fixture = Fixture::new();
        fixture.put("charts/splicing.scxml", SPLICING);
        fixture.put("fragments/acts.fragment.xml", SPLICED_ACT);
        let charts = ["charts/splicing.scxml".to_string()];
        let unsearched = unjudged_premises(fixture.root(), &charts, &[], &[])
            .expect_err("no directory searched holds the fragment");
        assert_eq!(unsearched.len(), 1, "{unsearched:#?}");
        assert!(
            unsearched[0].starts_with("the statechart charts/splicing.scxml cannot be read: "),
            "{unsearched:#?}"
        );
        let searched = [fixture.root().join("fragments")];
        assert_eq!(
            unjudged_premises(fixture.root(), &charts, &[], &searched)
                .map(texts)
                .expect("the fragment is found on the directory"),
            [
                "charts/splicing.scxml: <sce:action name=\"notify\"> in the state waiting: a host \
              operation no seam covers"
            ]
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
            pure: false,
            documents: vec![("seams/link_tx.scxml".to_string(), SEAM.to_string())],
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
                &Account::default(),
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

    /// docs/adr/0050, the amendment of 2026-12-08: an implementation that
    /// names no limits is built at the limits of the run that reads the
    /// manifest, and one that names its own is built at those, whole. Turns
    /// red if an entry without `limits` is read as written under a run that is
    /// given limits, or the run's are laid under the ones an entry names.
    #[test]
    fn an_implementation_that_names_no_limits_is_built_at_the_runs() {
        let silent = parse(&example().to_string()).expect("a manifest");
        let mut naming = example();
        naming["implementations"][0]["limits"] = json!({"frame_max": 64});
        let naming = parse(&naming.to_string()).expect("a manifest");
        let mut as_written = example();
        as_written["implementations"][0]["limits"] = json!({});
        let as_written = parse(&as_written.to_string()).expect("a manifest");
        let built_at = |manifest: &Manifest| implementations_of(manifest)[0].limits.words();
        {
            let _run = crate::limits::scope(&Limits::none());
            assert!(built_at(&silent).is_empty());
            assert_eq!(built_at(&naming), ["frame_max=64"]);
        }
        let run = Limits::parse(["burst=4", "frame_max=2048"]).expect("limits");
        let _run = crate::limits::scope(&run);
        assert_eq!(built_at(&silent), ["burst=4", "frame_max=2048"]);
        assert_eq!(built_at(&naming), ["frame_max=64"]);
        assert!(built_at(&as_written).is_empty());
        assert_eq!(
            implementations_of(&silent)[0].label(),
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

    /// A seam of a world, whose operation answers an enumeration of a
    /// document beside it.
    const RELEASE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="stock">
  <sce:import kind="enum" src="outcome.scxml" as="tx_result"/>
  <sce:world>
    <sce:call name="take" result="uint16">
      <sce:param name="wanted" type="uint16"/>
      <sce:ensure cond="result &lt;= wanted"/>
    </sce:call>
  </sce:world>
  <sce:operation name="release" result="enum:tx_result">
    <sce:param name="count" type="uint16"/>
  </sce:operation>
</scxml>
"#;
    /// The enumeration [`RELEASE`] imports.
    const OUTCOME: &str = include_str!("../../../../../stdlib/link/tx_result.scxml");

    /// The files of [`deployed`]'s tree, each with its text, but the seam's units.
    const DEPLOYED: &[(&str, &str)] = &[
        ("README.md", "a tree\n"),
        (
            "Cargo.toml",
            "[workspace]\nresolver = \"2\"\nmembers = [\"bodies\", \"libs/*\", \"other\"]\n\
             default-members = [\"other\"]\n\n\
             [workspace.dependencies]\nbytes_of = { path = \"libs/bytes\" }\n",
        ),
        ("Cargo.lock", "# a lock\n"),
        (".cargo/config.toml", "[term]\nquiet = false\n"),
        (
            "bodies/Cargo.toml",
            "[package]\nname = \"bodies\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nbytes_of = { workspace = true }\n",
        ),
        (
            "bodies/src/lib.rs",
            "pub mod stock_bodies;\npub const TABLE: &str = bytes_of::TABLE;\n",
        ),
        ("bodies/src/stock_bodies.rs", "pub struct Stock;\n"),
        ("bodies/.held/notes.txt", "hidden\n"),
        ("bodies/target/debug/built", "built\n"),
        (
            "libs/bytes/Cargo.toml",
            "[package]\nname = \"bytes_of\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        (
            "libs/bytes/src/lib.rs",
            "pub const TABLE: &str = include_str!(\"../../../shared/table.txt\");\n",
        ),
        ("shared/table.txt", "a table\n"),
        ("shared/unnamed.txt", "no table\n"),
        (
            "other/Cargo.toml",
            "[package]\nname = \"other\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        ("other/src/lib.rs", "pub fn other() {}\n"),
        (
            "cbody/stock.c",
            "#include \"stock_body.h\"\n\nvoid stock_release(void) { take(count); }\n",
        ),
        ("cbody/stock_body.h", "#include \"generated/stock.h\"\n"),
        ("cbody/generated/unused.h", "/* beside the header */\n"),
        ("charts/acting.scxml", ACTING),
        ("charts/stock.scxml", RELEASE),
        ("charts/outcome.scxml", OUTCOME),
        ("charts/unnamed.scxml", STOCK),
    ];

    /// The units `generate` writes of [`RELEASE`] in [`deployed`]'s tree.
    const DEPLOYED_UNITS: &[&str] = &["bodies/src/generated/stock.rs", "cbody/generated/stock.h"];

    /// A work tree of no repository that holds a body of [`RELEASE`] in each lane,
    /// a workspace, a statechart, and files no judgement reads; and its
    /// manifest.
    fn deployed() -> (Fixture, PathBuf) {
        let fixture = Fixture {
            dir: WorkDir::new("test-seams").expect("a working directory"),
        };
        for (name, text) in DEPLOYED {
            fixture.put(name, text);
        }
        for unit in DEPLOYED_UNITS {
            fixture.generate_of(
                "charts/stock.scxml",
                unit,
                "/* a unit */\n",
                &Limits::none(),
            );
        }
        let manifest = json!({
            "v": 1,
            "implementations": [
                {
                    "seam": "charts/stock.scxml",
                    "lane": "rust",
                    "crate": "bodies",
                    "type": "Stock",
                    "file": "bodies/src/stock_bodies.rs",
                    "interface": "crate::generated::stock",
                    "mutants": [{"breaks": "a name", "from": "Stock", "to": "Other"}]
                },
                {
                    "seam": "charts/stock.scxml",
                    "lane": "c11",
                    "prefix": "stock",
                    "file": "cbody/stock.c",
                    "interface": "cbody/generated/stock.h",
                    "mutants": [
                        {"breaks": "a count", "from": "count", "to": "0"},
                        {"breaks": "a call", "from": "take(", "to": "give("}
                    ]
                }
            ],
            "statecharts": ["charts/acting.scxml"]
        });
        fixture.put("seams.json", &manifest.to_string());
        let path = fixture.root().join("seams.json");
        (fixture, path)
    }

    /// The generator the units of these tests are listed by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// The names of the units of [`deployed`]'s manifest.
    const DECLARATION_UNIT: &str = "seams.json/declaration";
    const RUST_UNIT: &str = "rust/bodies/src/stock_bodies.rs [Stock]";
    const C11_UNIT: &str = "c11/cbody/stock.c [stock]";

    /// The units of the manifest at `manifest` over the tree at `root`.
    fn listed(manifest: &Path, root: &Path) -> Vec<Listed> {
        units(WRITER, manifest, root, &[]).expect("the units are listed")
    }

    /// The paths of the files `unit` reads.
    fn paths(unit: &Listed) -> Vec<&str> {
        unit.inputs
            .iter()
            .map(|input| input.path.as_str())
            .collect()
    }

    /// Every file under `dir`, by its path from `root`, with its bytes.
    fn held_under(root: &Path, dir: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).expect("a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                held_under(root, &path, into);
            } else {
                let name = path.strip_prefix(root).expect("under the root");
                into.insert(
                    name.to_string_lossy().into_owned(),
                    std::fs::read(&path).expect("read"),
                );
            }
        }
    }

    /// docs/adr/0238, D3: the units of a seams manifest are its declaration and
    /// each implementation, each with every file a judgement of it reads, of a
    /// tree that is no repository. Turns red if a file a judgement reads leaves
    /// a unit (a package taken by a path, the workspace's manifest, the lock,
    /// cargo's configuration, a file a source includes from outside its
    /// package, a header beside a C11 body, a document a seam imports), if one
    /// it does not read enters one (another member of the workspace, what a
    /// build wrote, a hidden directory, a seam no implementation names), or if
    /// the list asks Git, which holds nothing here.
    #[test]
    fn each_unit_names_the_files_a_judgement_of_it_reads() {
        let (fixture, manifest) = deployed();
        let units = listed(&manifest, fixture.root());
        assert_eq!(
            units
                .iter()
                .map(|unit| (unit.unit.as_str(), unit.kind, unit.weight))
                .collect::<Vec<_>>(),
            [
                (DECLARATION_UNIT, "declaration", 1),
                (RUST_UNIT, "implementation", 2),
                (C11_UNIT, "implementation", 3),
            ]
        );
        assert_eq!(
            paths(&units[0]),
            [
                "bodies/Cargo.toml",
                "bodies/src/generated/stock.rs",
                "bodies/src/stock_bodies.rs",
                "cbody/generated/stock.h",
                "cbody/stock.c",
                "charts/acting.scxml",
                "charts/outcome.scxml",
                "charts/stock.scxml",
                "seams.json",
            ]
        );
        assert_eq!(
            paths(&units[1]),
            [
                ".cargo/config.toml",
                "Cargo.lock",
                "Cargo.toml",
                "bodies/Cargo.toml",
                "bodies/src/generated/stock.rs",
                "bodies/src/lib.rs",
                "bodies/src/stock_bodies.rs",
                "charts/outcome.scxml",
                "charts/stock.scxml",
                "libs/bytes/Cargo.toml",
                "libs/bytes/src/lib.rs",
                "shared/table.txt",
            ]
        );
        assert_eq!(
            paths(&units[2]),
            [
                "cbody/generated/stock.h",
                "cbody/generated/unused.h",
                "cbody/stock.c",
                "cbody/stock_body.h",
                "charts/outcome.scxml",
                "charts/stock.scxml",
            ]
        );
    }

    /// The lock of [`deployed`]'s tree where the package a body takes by a path
    /// takes two of a registry, one of which another member takes at another
    /// version.
    const LOCK: &str = r#"version = 3

[[package]]
name = "bodies"
version = "0.1.0"
dependencies = [
 "bytes_of",
]

[[package]]
name = "bytes_of"
version = "0.1.0"
dependencies = [
 "itoa",
 "ryu 1.0.2",
]

[[package]]
name = "itoa"
version = "1.0.18"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "8f42a60cbdf9a97f5d2305f08a87dc4e09308d1276d28c869c684d7777685682"
dependencies = [
 "of_another_platform",
]

[[package]]
name = "of_another_platform"
version = "0.2.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "0000000000000000000000000000000000000000000000000000000000000002"

[[package]]
name = "other"
version = "0.1.0"
dependencies = [
 "ryu 1.0.9",
]

[[package]]
name = "ryu"
version = "1.0.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "0000000000000000000000000000000000000000000000000000000000000003"

[[package]]
name = "ryu"
version = "1.0.9"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "0000000000000000000000000000000000000000000000000000000000000004"
"#;

    /// [`deployed`], its tree taking packages of a registry as [`LOCK`] holds
    /// them.
    fn deployed_of_a_registry() -> (Fixture, PathBuf) {
        let (fixture, manifest) = deployed();
        fixture.put(
            "libs/bytes/Cargo.toml",
            "[package]\nname = \"bytes_of\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nitoa = \"1\"\nryu = \"=1.0.2\"\n",
        );
        fixture.put("Cargo.lock", LOCK);
        (fixture, manifest)
    }

    /// docs/adr/0238, order step 3: a package of a registry is no file of the
    /// tree, and a unit names each its lock resolves for the body, by its
    /// checksum. Turns red if one a package takes in turn leaves the unit (for
    /// another platform, too), if another version than the lock's or one only
    /// another member takes enters it, or if a unit of no Rust body has any.
    #[test]
    fn a_unit_names_each_package_of_a_registry_its_lock_resolves_for_the_body() {
        let (fixture, manifest) = deployed_of_a_registry();
        let units = listed(&manifest, fixture.root());
        let named: Vec<(&str, &str)> = units[1]
            .packages
            .iter()
            .map(|package| (package.name.as_str(), package.version.as_str()))
            .collect();
        assert_eq!(units[1].unit, RUST_UNIT);
        assert_eq!(
            named,
            [
                ("itoa", "1.0.18"),
                ("of_another_platform", "0.2.0"),
                ("ryu", "1.0.2"),
            ]
        );
        assert_eq!(
            units[1].packages[0].sha256.as_deref(),
            Some("8f42a60cbdf9a97f5d2305f08a87dc4e09308d1276d28c869c684d7777685682")
        );
        assert!(units[0].packages.is_empty() && units[2].packages.is_empty());
    }

    /// Turns red if a unit is listed whose packages nothing holds: a body that
    /// takes one of a registry in a tree with no lock, or with a lock that does not
    /// hold the body's own package or one it names, has no key of what it is built
    /// from.
    #[test]
    fn a_body_whose_packages_no_lock_holds_is_refused() {
        let (fixture, manifest) = deployed_of_a_registry();
        let refused = || match units(WRITER, &manifest, fixture.root(), &[]) {
            Err(FormalError::Declaration { problems, .. }) => problems.join("; "),
            other => panic!("the declaration is refused, not {other:?}"),
        };
        fixture.put(
            "Cargo.lock",
            &LOCK.replace("name = \"itoa\"", "name = \"itoo\""),
        );
        assert!(
            refused().contains("Cargo.lock names the package itoa, which it does not hold"),
            "{}",
            refused()
        );
        fixture.put("Cargo.lock", "version = 3\n");
        assert!(
            refused().contains("Cargo.lock holds no package bodies"),
            "{}",
            refused()
        );
        std::fs::remove_file(fixture.root().join("Cargo.lock")).expect("removed");
        assert!(
            refused()
                .contains("libs/bytes/Cargo.toml takes itoa from a registry, and no Cargo.lock"),
            "{}",
            refused()
        );
    }

    /// Turns red if a package cargo's configuration takes from a directory of the
    /// tree is named as one of a registry: it is among the unit's files.
    #[test]
    fn a_package_the_tree_carries_is_one_of_its_files() {
        let (fixture, manifest) = deployed_of_a_registry();
        fixture.put(
            ".cargo/config.toml",
            "[source.crates-io]\nreplace-with = \"carried\"\n\n\
             [source.carried]\ndirectory = \"carried\"\n",
        );
        fixture.put("carried/itoa/src/lib.rs", "");
        let units = listed(&manifest, fixture.root());
        assert!(units[1].packages.is_empty(), "{:?}", units[1].packages);
        assert!(paths(&units[1]).contains(&"carried/itoa/src/lib.rs"));
    }

    /// docs/adr/0238, D3: a unit's key moves when one of its files moves, and
    /// only then. Every file of the tree is written otherwise in turn, those no
    /// unit names among them, and the keys that move are those of the units
    /// that name a file that moved, no more and no fewer. Turns red if a file
    /// is listed and left out of the key, or moves a key and is not listed.
    #[test]
    fn a_unit_s_key_moves_when_one_of_its_files_moves_and_only_then() {
        let (fixture, manifest) = deployed();
        let root = fixture.root();
        let snapshot = || {
            let mut held = BTreeMap::new();
            held_under(root, root, &mut held);
            held
        };
        let before = listed(&manifest, root);
        assert_eq!(
            listed(&manifest, root),
            before,
            "the control: nothing moved, so no key does"
        );
        let whole = snapshot();
        let mut moved_nothing = 0;
        let mut moved_something = 0;
        for name in whole.keys() {
            let mut bytes = whole[name].clone();
            bytes.push(b'\n');
            std::fs::write(root.join(name), bytes).expect("written otherwise");
            if ["charts/stock.scxml", "charts/outcome.scxml"].contains(&name.as_str()) {
                // The seam's units state the digest of its documents.
                for unit in DEPLOYED_UNITS {
                    fixture.generate_of(
                        "charts/stock.scxml",
                        unit,
                        "/* a unit */\n",
                        &Limits::none(),
                    );
                }
            }
            let now = snapshot();
            let changed: BTreeSet<&str> = whole
                .iter()
                .filter(|(name, bytes)| now[*name] != **bytes)
                .map(|(name, _)| name.as_str())
                .collect();
            assert!(
                changed.contains(name.as_str()),
                "{name} is written otherwise"
            );
            let expected: BTreeSet<&str> = before
                .iter()
                .filter(|unit| paths(unit).iter().any(|path| changed.contains(path)))
                .map(|unit| unit.unit.as_str())
                .collect();
            let after = listed(&manifest, root);
            let moved: BTreeSet<&str> = before
                .iter()
                .zip(&after)
                .filter(|(was, is)| was.key != is.key)
                .map(|(was, _)| was.unit.as_str())
                .collect();
            assert_eq!(moved, expected, "{name} is written otherwise");
            if moved.is_empty() {
                moved_nothing += 1;
            } else {
                moved_something += 1;
            }
            for (name, bytes) in &whole {
                std::fs::write(root.join(name), bytes).expect("restored");
            }
        }
        assert_eq!(listed(&manifest, root), before, "restored, unmoved");
        assert_eq!(
            (moved_nothing, moved_something),
            (7, 18),
            "files of both kinds are written otherwise"
        );
    }

    /// The limits a run gives an implementation that names none are part of
    /// what it is judged at, so they move its key; one that names its own is
    /// judged at those. Turns red if the limits of the run leave the key.
    #[test]
    fn the_limits_of_the_run_are_part_of_a_unit_s_entry() {
        let entry = json!({"seam": "s"});
        assert_eq!(at_the_limits(&entry, &Limits::none()), entry);
        let at = |words: &[&str]| at_the_limits(&entry, &Limits::parse(words).expect("limits"));
        assert_ne!(at(&["frame_max=64"]), entry);
        assert_ne!(at(&["frame_max=64"]), at(&["frame_max=2048"]));
    }

    /// docs/adr/0238, D3: the declared inputs are the tree. A directory that
    /// holds the files the units name and nothing else, with no repository,
    /// gives the same units under the same keys, and the same premises. Turns
    /// red if the judge reads a file of the tree its units leave out, or keys
    /// where the tree stands.
    #[test]
    fn a_copy_of_the_declared_files_alone_is_judged_as_the_tree_is() {
        let (fixture, manifest) = deployed();
        let units = listed(&manifest, fixture.root());
        let copy = WorkDir::new("test-seams-copy").expect("a working directory");
        for path in units.iter().flat_map(paths) {
            let to = copy.path().join(path);
            std::fs::create_dir_all(to.parent().expect("a directory")).expect("made");
            std::fs::copy(fixture.root().join(path), to).expect("copied");
        }
        assert!(!copy.path().join("README.md").exists());
        assert_eq!(listed(&copy.path().join("seams.json"), copy.path()), units);
        let premises = |root: &Path| {
            let root = dunce::canonicalize(root).expect("a root");
            Opened::read(&root.join("seams.json"), &root, &[])
                .map(|opened| texts(opened.premises))
                .expect("the declaration holds")
        };
        assert_eq!(premises(copy.path()), premises(fixture.root()));
        assert_eq!(premises(copy.path()).len(), 2);
        std::fs::remove_file(copy.path().join("cbody/stock_body.h")).expect("removed");
        assert_ne!(
            listed(&copy.path().join("seams.json"), copy.path()),
            units,
            "a file that is not there is in no list"
        );
        std::fs::remove_file(copy.path().join("charts/outcome.scxml")).expect("removed");
        assert!(
            super::units(WRITER, &copy.path().join("seams.json"), copy.path(), &[]).is_err(),
            "a document that is not there refuses the declaration"
        );
    }

    /// docs/adr/0238, order step 4: what `--alone` writes of an implementation is a
    /// manifest of that one, whose unit reads the same files under the same key.
    /// Turns red if the text moves with another entry or with how the manifest is
    /// spelled, stays when its own entry moves, or is written of a name that is no
    /// implementation's or two's.
    #[test]
    fn an_implementation_alone_is_a_manifest_of_its_entry() {
        let (fixture, manifest) = deployed();
        let root = fixture.root();
        let whole = listed(&manifest, root);
        let read = |path: &Path| -> Value {
            serde_json::from_str(&std::fs::read_to_string(path).expect("read")).expect("JSON")
        };
        let before = read(&manifest);
        let alone_of = |unit: &str| alone(&manifest, unit).expect("the manifest of one");
        let written = [RUST_UNIT, C11_UNIT].map(alone_of);
        for (at, text) in written.iter().enumerate() {
            let value: Value = serde_json::from_str(text).expect("JSON");
            assert!(validator(&schema()).is_valid(&value), "{text}");
            fixture.put("alone.json", text);
            let of_one = listed(&root.join("alone.json"), root);
            assert_eq!(of_one.len(), 2, "{text}");
            assert_eq!(
                of_one[1],
                whole[at + 1],
                "the unit is the same, key and all"
            );
        }

        let mut other = before.clone();
        other["implementations"][1]["mutants"][0]["breaks"] = json!("another count");
        other["statecharts"] = json!([]);
        fixture.put(
            "seams.json",
            &serde_json::to_string_pretty(&other).expect("JSON"),
        );
        assert_eq!(alone_of(RUST_UNIT), written[0], "another entry moved");
        assert_ne!(alone_of(C11_UNIT), written[1], "its own entry moved");

        let refused = |unit: &str| match alone(&manifest, unit) {
            Err(FormalError::Declaration { problems, .. }) => problems.join("; "),
            other => panic!("the name is refused, not {other:?}"),
        };
        assert!(refused("rust/bodies/src/stock_bodies.rs [Gone]")
            .contains("[Gone]: no implementation of the manifest is named so"));
        let mut twice = before;
        twice["implementations"][1] = twice["implementations"][0].clone();
        fixture.put("seams.json", &twice.to_string());
        assert!(refused(RUST_UNIT).contains("2 implementations of the manifest are named so"));
    }

    /// [`deployed`]'s manifest at `manifest`, written with each implementation
    /// weighed as `weights` says, in their order.
    fn weighed(fixture: &Fixture, manifest: &Path, weights: [u64; 2]) {
        let mut value: Value =
            serde_json::from_str(&std::fs::read_to_string(manifest).expect("read")).expect("JSON");
        for (at, weight) in weights.into_iter().enumerate() {
            value["implementations"][at]["weight"] = json!(weight);
        }
        assert!(validator(&schema()).is_valid(&value), "{value}");
        fixture.put("seams.json", &value.to_string());
    }

    /// docs/adr/0170, "Amended 2026-12-31": a weight is what a plan of parts reads
    /// and nothing a verdict is kept under. Turns red if a list weighs a body
    /// otherwise than its entry, or a weight moves the key of a body's unit or the
    /// text a run of the body alone is given, so that a figure measured anew would
    /// prove every body again.
    #[test]
    fn a_weight_moves_the_plan_and_no_key() {
        let (fixture, manifest) = deployed();
        let root = fixture.root();
        let bodies = || -> Vec<(u64, String)> {
            listed(&manifest, root)
                .into_iter()
                .skip(1)
                .map(|unit| (unit.weight, unit.key))
                .collect()
        };
        let texts =
            || [RUST_UNIT, C11_UNIT].map(|unit| alone(&manifest, unit).expect("a manifest"));
        let (before, alone_before) = (bodies(), texts());
        assert_eq!(
            [before[0].0, before[1].0],
            [2, 3],
            "a proof and its mutants"
        );
        weighed(&fixture, &manifest, [90, 5]);
        let after = bodies();
        assert_eq!([after[0].0, after[1].0], [90, 5]);
        assert_eq!([&after[0].1, &after[1].1], [&before[0].1, &before[1].1]);
        assert_eq!(texts(), alone_before);
    }

    /// ADR 0120, D3; docs/adr/0170, "Amended 2026-12-31": a run of one part judges
    /// the bodies of that part and no other. No tool is there, so each run ends at
    /// the first checker its part needs, which says whose body it holds, and a part
    /// of no body holds. Turns red if a part judges a body of another, if the
    /// heaviest is not the first part's, if a part asks for a checker none of its
    /// bodies needs, or if a declaration that does not hold passes a part that holds
    /// no body of it.
    #[test]
    fn a_part_judges_its_bodies_and_the_whole_declaration() {
        let (fixture, manifest) = deployed();
        let no_tools = WorkDir::new("test-seams-no-tools").expect("a working directory");
        let judged = |shard: (usize, usize)| {
            let mut said = Vec::new();
            let mut out = |line: &str| said.push(line.to_string());
            let mut detail = |_: &str| {};
            let ended = check(
                &manifest,
                &Options {
                    generator: WRITER,
                    root: fixture.root(),
                    megabytes: 1,
                    include_dirs: &[],
                    refuse_premises: false,
                    apart: &[],
                    tools: Some(no_tools.path()),
                    crates: None,
                    shard: Some(shard),
                },
                &mut Report {
                    out: &mut out,
                    detail: &mut detail,
                },
            );
            (ended, said)
        };
        let needs = |shard: (usize, usize)| match judged(shard) {
            (Err(FormalError::ToolUnavailable { tool, .. }), said) => {
                let held = format!("shard {} of {}, 1 of 2 implementation(s)", shard.0, shard.1);
                assert_eq!(said.last(), Some(&held));
                tool
            }
            (other, said) => panic!("no tool is there, not {other:?}: {said:?}"),
        };
        assert_eq!([needs((1, 2)), needs((2, 2))], ["CBMC", "Kani"]);
        weighed(&fixture, &manifest, [90, 5]);
        assert_eq!([needs((1, 2)), needs((2, 2))], ["Kani", "CBMC"]);

        let (ended, said) = judged((3, 3));
        ended.expect("a part of no body holds");
        assert_eq!(
            said[said.len() - 2..],
            [
                "shard 3 of 3, 0 of 2 implementation(s)",
                "every implementation of shard 3 of 3 is as declared"
            ]
        );
        fixture.put("bodies/src/stock_bodies.rs", "pub struct Renamed;\n");
        match judged((3, 3)).0 {
            Err(FormalError::Declaration { problems, .. }) => {
                assert_eq!(problems.len(), 1, "{problems:?}");
                assert!(problems[0].contains("its text is there 0 times"));
            }
            other => panic!("the declaration does not hold, not {other:?}"),
        }
    }

    /// docs/adr/0238, order step 4: a run whose bodies are judged apart judges the
    /// declaration and its premises, over a tree that holds the files the
    /// declaration's unit names and no other, and with no tool where it looks for
    /// them. Turns red if it reads what a body alone is built from, asks for a tool,
    /// lets a premise through that no assumption names, or takes names that leave a
    /// body with no run or are no implementation's.
    #[test]
    fn a_run_whose_bodies_are_judged_apart_judges_the_declaration_alone() {
        let (fixture, manifest) = deployed();
        let copy = WorkDir::new("test-seams-apart").expect("a working directory");
        for path in paths(&listed(&manifest, fixture.root())[0]) {
            let to = copy.path().join(path);
            std::fs::create_dir_all(to.parent().expect("a directory")).expect("made");
            std::fs::copy(fixture.root().join(path), to).expect("copied");
        }
        assert!(!copy.path().join("bodies/src/lib.rs").exists());
        let no_tools = copy.path().join("no-tools");
        let judged = |apart: &[&str], refuse_premises: bool| {
            let apart: Vec<String> = apart.iter().map(ToString::to_string).collect();
            let mut said = Vec::new();
            let mut out = |line: &str| said.push(line.to_string());
            let mut detail = |_: &str| {};
            let ended = check(
                &copy.path().join("seams.json"),
                &Options {
                    generator: WRITER,
                    root: copy.path(),
                    megabytes: 1,
                    include_dirs: &[],
                    refuse_premises,
                    apart: &apart,
                    tools: Some(&no_tools),
                    crates: None,
                    shard: None,
                },
                &mut Report {
                    out: &mut out,
                    detail: &mut detail,
                },
            );
            (ended, said)
        };

        let (ended, said) = judged(&[RUST_UNIT, C11_UNIT], false);
        ended.expect("the declaration holds");
        assert_eq!(
            said.last().map(String::as_str),
            Some("the declaration holds; 2 implementation(s) are judged apart")
        );
        assert_eq!(
            said.iter()
                .filter(|line| line.starts_with("--   an unjudged premise: "))
                .count(),
            3,
            "the act, the invocation and the C11 body: {said:?}"
        );

        match judged(&[RUST_UNIT, C11_UNIT], true).0 {
            Err(FormalError::PremiseUnjudged { premises, .. }) => assert_eq!(premises.len(), 3),
            other => panic!("the premises are refused, not {other:?}"),
        }

        let refused = |apart: &[&str]| match judged(apart, true) {
            (Err(FormalError::Declaration { problems, .. }), said) => {
                let lines: Vec<String> = problems.iter().map(|p| format!("FAIL {p}")).collect();
                assert_eq!(said, lines, "each is said, and nothing else is judged");
                problems
            }
            (other, _) => panic!("the names are refused, not {other:?}"),
        };
        let left_out = refused(&[RUST_UNIT]);
        assert_eq!(left_out.len(), 1, "{left_out:?}");
        assert!(left_out[0].starts_with(&format!("{C11_UNIT}: no run judges it")));
        let unknown = refused(&[RUST_UNIT, C11_UNIT, "c11/gone.c [gone]"]);
        assert_eq!(unknown.len(), 1, "{unknown:?}");
        assert!(unknown[0].starts_with("--apart c11/gone.c [gone]: no implementation"));
    }

    /// docs/adr/0238, order step 4: a directory a C11 body's headers are searched in is
    /// read with the body, whose unit names its files, and not with the declaration,
    /// whose unit names none of them. Turns red if the run of the declaration asks for
    /// the directory, or if a judgement of the body takes one that is not there or holds
    /// no file.
    #[test]
    fn a_directory_a_body_searches_is_read_with_the_body() {
        let (fixture, manifest) = deployed();
        let root = fixture.root();
        let mut value: Value =
            serde_json::from_str(&std::fs::read_to_string(&manifest).expect("read")).expect("JSON");
        value["implementations"][1]["include"] = json!(["headers"]);
        fixture.put("seams.json", &value.to_string());
        let refused = || match super::units(WRITER, &manifest, root, &[]) {
            Err(FormalError::Declaration { problems, .. }) => problems,
            other => panic!("the directory is refused, not {other:?}"),
        };
        let apart = [RUST_UNIT, C11_UNIT].map(str::to_string);
        let declaration_holds = || {
            check(
                &manifest,
                &Options {
                    generator: WRITER,
                    root,
                    megabytes: 1,
                    include_dirs: &[],
                    refuse_premises: false,
                    apart: &apart,
                    tools: None,
                    crates: None,
                    shard: None,
                },
                &mut Report {
                    out: &mut |_: &str| {},
                    detail: &mut |_: &str| {},
                },
            )
            .expect("the declaration holds");
        };
        let name = "cbody/stock.c of charts/stock.scxml";
        assert_eq!(
            refused(),
            [format!("{name}: headers of include: no such directory")]
        );
        declaration_holds();
        std::fs::create_dir_all(root.join("headers/deeper")).expect("made");
        assert_eq!(
            refused(),
            [format!(
                "{name}: headers of include: holds no file, so no header is found there"
            )]
        );
        fixture.put("headers/deeper/bound.h", "/* a bound */\n");
        let units = listed(&manifest, root);
        assert!(paths(&units[2]).contains(&"headers/deeper/bound.h"));
        assert!(!paths(&units[0]).contains(&"headers/deeper/bound.h"));
        declaration_holds();
    }

    /// The accounts of the manifest at `manifest`, with the implementation each
    /// is of.
    fn opened(manifest: &Path, root: &Path) -> Vec<Judged> {
        Opened::read(manifest, root, &[])
            .and_then(|opened| opened.judged(manifest, root))
            .expect("the declaration holds")
    }

    /// An implementation is judged in a directory that holds its unit's files
    /// and nothing else. Turns red if the copy holds a file the unit does not
    /// name, leaves one out, holds another text than the tree but in the
    /// workspace's manifest, whose members are the packages the body is built
    /// from, or writes through to the tree.
    #[test]
    fn the_copy_holds_the_files_of_the_unit_and_nothing_else() {
        let (fixture, manifest) = deployed();
        let root = dunce::canonicalize(fixture.root()).expect("a root");
        for judged in opened(&manifest, &root) {
            let (_dir, tree) = copied("test-seams-stage", &judged.implementation, &judged.account)
                .expect("staged");
            let mut staged = BTreeMap::new();
            held_under(&tree, &tree, &mut staged);
            let named: Vec<&str> = judged.account.files().map(|(path, _)| path).collect();
            assert_eq!(staged.keys().collect::<Vec<_>>(), named);
            for (path, bytes) in judged.account.files() {
                if path == "Cargo.toml" {
                    let text = String::from_utf8(staged[path].clone()).expect("text");
                    let table: toml::Table = text.parse().expect("a manifest");
                    let workspace = &table["workspace"];
                    assert_eq!(
                        workspace["members"],
                        toml::Value::from(vec!["bodies", "libs/bytes"])
                    );
                    assert!(workspace.get("default-members").is_none());
                    assert_eq!(
                        workspace["dependencies"]["bytes_of"]["path"].as_str(),
                        Some("libs/bytes")
                    );
                } else {
                    assert_eq!(staged[path], bytes, "{path}");
                }
            }
            let body = &judged.implementation.file;
            std::fs::write(tree.join(body), "changed").expect("written");
            assert_ne!(
                std::fs::read_to_string(root.join(body)).expect("read"),
                "changed",
                "the tree is never written"
            );
        }
    }

    /// The copy the body of `judged`, of the crate at `krate`, is judged in by the
    /// tools of the account.
    fn of_the_account(judged: &Judged, krate: &str) -> Staged {
        staged(
            &Tools::of_the_account().expect("a home"),
            &Archives::declared(None),
            &judged.implementation,
            &judged.account,
            krate,
        )
        .expect("staged")
    }

    /// The program `cargo` that built this test, run in `dir` with `args`,
    /// building into `target` with that release's compiler.
    fn cargo(dir: &Path, target: &Path, args: &[&str]) -> std::process::Output {
        let cargo = Path::new(env!("CARGO"));
        let rustc = cargo.with_file_name(format!("rustc{}", std::env::consts::EXE_SUFFIX));
        std::process::Command::new(cargo)
            .args(args)
            .current_dir(dir)
            .env("CARGO_TARGET_DIR", target)
            .env("RUSTC", rustc)
            .env_remove("RUSTFLAGS")
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env_remove("RUSTC_WRAPPER")
            .env_remove("RUSTC_WORKSPACE_WRAPPER")
            .output()
            .expect("cargo runs")
    }

    /// docs/adr/0238, D3: a file a body needs and its unit lacks is not there for
    /// a checker to read, so the body does not build, rather than being judged
    /// over a file no key holds. The control builds in its copy, which no
    /// other member of the workspace is in. Turns red if a copy lacks what
    /// cargo reads of the tree, or holds more than its unit names (the tree
    /// linked into it).
    #[test]
    fn a_body_that_reads_a_file_its_unit_lacks_does_not_build_in_its_copy() {
        let (fixture, manifest) = deployed();
        let root = dunce::canonicalize(fixture.root()).expect("a root");
        let target = WorkDir::new("test-seams-target").expect("a working directory");
        let check = |dir: &Path| cargo(dir, target.path(), &["check", "--lib", "--offline"]);
        let staged = || {
            let judged = opened(&manifest, &root).remove(0);
            of_the_account(&judged, "bodies")
        };
        let whole = staged();
        let built = check(&whole.crate_dir);
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
        // A path a macro of the source spells is one no reading of its tokens
        // finds.
        fixture.put(
            "bodies/src/lib.rs",
            "pub mod stock_bodies;\n\
             macro_rules! place { () => { \"../../shared/unnamed.txt\" } }\n\
             pub const TABLE: &str = include_str!(place!());\n",
        );
        let in_the_tree = check(&root.join("bodies"));
        assert!(
            in_the_tree.status.success(),
            "the control: the body builds over the whole tree: {}",
            String::from_utf8_lossy(&in_the_tree.stderr)
        );
        let refused = check(&staged().crate_dir);
        let said = String::from_utf8_lossy(&refused.stderr);
        assert!(!refused.status.success(), "{said}");
        assert!(said.contains("shared/unnamed.txt"), "{said}");
    }

    /// This repository's root and its seams manifest.
    fn repository() -> (PathBuf, PathBuf) {
        let root =
            dunce::canonicalize(Path::new(crate::PACKAGE_DIR).join("..")).expect("the repository");
        let manifest = root.join("docs/formal/seams.json");
        (root, manifest)
    }

    /// The files a rule of `make` at `text` says its target is made of, as a
    /// compiler writes one: each name with its spaces escaped.
    fn made_of(text: &str) -> Vec<PathBuf> {
        text.replace("\\\n", " ")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| line.split_once(": "))
            .flat_map(|(_, files)| {
                files
                    .replace("\\ ", "\u{0}")
                    .split_whitespace()
                    .map(|file| PathBuf::from(file.replace('\u{0}', " ")))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// docs/adr/0238, D3: the unit of each Rust implementation of
    /// docs/formal/seams.json names every file its judgement reads, held by the
    /// compiler's own record: each crate is built over the whole tree and every
    /// file of the tree rustc says it read is one the unit names, and every
    /// package of a registry cargo says it built is one too, by its version; and
    /// it builds in the unit's copy, where cargo finds each file it reads or
    /// fails. Turns red if a crate of the manifest reads a file, or takes a
    /// package, its account does not hold.
    #[test]
    fn rustc_reads_no_file_the_units_of_this_repository_leave_out() {
        let (root, manifest) = repository();
        let target = WorkDir::new("test-seams-target").expect("a working directory");
        let mut crates = BTreeSet::new();
        for judged in opened(&manifest, &root) {
            let Lane::Rust { krate, .. } = &judged.implementation.lane else {
                continue;
            };
            if !crates.insert(krate.clone()) {
                continue;
            }
            let into = target.path().join(krate);
            let built = cargo(
                &root.join(krate),
                &into,
                &["check", "--lib", "--locked", "--message-format=json"],
            );
            assert!(
                built.status.success(),
                "{krate}: {}",
                String::from_utf8_lossy(&built.stderr)
            );
            let packages: BTreeSet<String> = String::from_utf8_lossy(&built.stdout)
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .filter_map(|said| said["package_id"].as_str().map(str::to_string))
                .filter(|package| package.starts_with("registry+"))
                .collect();
            let held: BTreeSet<String> = judged
                .account
                .packages()
                .iter()
                .map(|p| format!("{}#{}@{}", p.source, p.name, p.version))
                .collect();
            assert!(!packages.is_empty(), "{krate} takes packages of a registry");
            let unheld: Vec<&String> = packages.difference(&held).collect();
            assert!(unheld.is_empty(), "{krate} is built from {unheld:?}");
            let mut read = BTreeSet::new();
            let mut records = BTreeMap::new();
            held_under(&into, &into, &mut records);
            for (name, bytes) in &records {
                if name.ends_with(".d") {
                    read.extend(made_of(&String::from_utf8_lossy(bytes)));
                }
            }
            let of_the_tree: BTreeSet<String> = read
                .iter()
                .map(|path| root.join(path))
                .filter(|path| path.starts_with(&root))
                .map(|path| inputs::name_of(&root, &path))
                .collect();
            let named: BTreeSet<&str> = judged.account.files().map(|(path, _)| path).collect();
            assert!(
                of_the_tree.contains(&judged.implementation.file),
                "the record of the build holds the body: {of_the_tree:?}"
            );
            let left_out: Vec<&String> = of_the_tree
                .iter()
                .filter(|path| !named.contains(path.as_str()))
                .collect();
            assert!(left_out.is_empty(), "{krate} is built from {left_out:?}");
            let copy = of_the_account(&judged, krate);
            let built = cargo(&copy.crate_dir, &into, &["check", "--lib"]);
            assert!(
                built.status.success(),
                "{krate} in its copy: {}",
                String::from_utf8_lossy(&built.stderr)
            );
        }
        assert!(!crates.is_empty(), "a Rust implementation is declared");
    }

    /// The same of each C11 implementation of docs/formal/seams.json: every
    /// file of the tree the preprocessor reads of the body and of the files
    /// compiled with it is one the unit names, and so is every file the
    /// generator reads to write its harness, whose text names no place it was
    /// written in once it is keyed. Turns red if a header leaves an account, or
    /// a key holds where the tree or the copy stands.
    #[test]
    fn a_c_compiler_reads_no_file_the_units_of_this_repository_leave_out() {
        let Some(gcc) = crate::toolchain::locate_any(&["gcc", "cc"]) else {
            crate::toolchain::skipped("the files a C11 body is compiled from: no gcc or cc");
            return;
        };
        let (root, manifest) = repository();
        let mut judged_bodies = 0;
        for judged in opened(&manifest, &root) {
            let implementation = &judged.implementation;
            let Lane::C11 {
                sources, include, ..
            } = &implementation.lane
            else {
                continue;
            };
            judged_bodies += 1;
            let mut args = vec!["-std=c11".to_string(), "-M".to_string()];
            args.extend(
                include
                    .iter()
                    .map(|dir| format!("-I{}", root.join(dir).display())),
            );
            args.push(root.join(&implementation.file).display().to_string());
            args.extend(
                sources
                    .iter()
                    .map(|source| root.join(source).display().to_string()),
            );
            let ran = std::process::Command::new(&gcc)
                .args(&args)
                .output()
                .expect("the C compiler runs");
            assert!(
                ran.status.success(),
                "{}",
                String::from_utf8_lossy(&ran.stderr)
            );
            let of_the_tree: BTreeSet<String> = made_of(&String::from_utf8_lossy(&ran.stdout))
                .iter()
                .filter(|path| path.starts_with(&root))
                .map(|path| inputs::name_of(&root, path))
                .collect();
            let named: BTreeSet<&str> = judged.account.files().map(|(path, _)| path).collect();
            assert!(of_the_tree.contains(&implementation.file));
            let left_out: Vec<&String> = of_the_tree
                .iter()
                .filter(|path| !named.contains(path.as_str()))
                .collect();
            assert!(left_out.is_empty(), "{}: {left_out:?}", implementation.file);

            let _limits = crate::limits::scope(&implementation.limits);
            let place = Path::new("/a/copy");
            let (harness, reads) = crate::query::reads_of(|| {
                crate::seam_c11_harness_file(
                    &root.join(&implementation.seam),
                    &[],
                    &crate::ForgeCompileOptions::default(),
                    &C11HarnessTarget {
                        interface: place.join(&implementation.interface),
                        body: place.join(&implementation.file),
                    },
                )
            });
            let harness = harness.expect("written").expect("a seam");
            assert_eq!(
                inputs::undeclared(&root, &reads, &judged.account),
                Vec::<String>::new()
            );
            assert!(
                !inputs::undeclared(&root, &reads, &Account::default()).is_empty(),
                "the control: the generator reads the seam's document"
            );
            assert!(
                harness.text.contains("/a/copy"),
                "the harness names the copy"
            );
            let keyed = placeless(&harness.text, &[place, &root]);
            assert!(!keyed.contains("/a/copy"), "{keyed}");
            assert!(!keyed.contains(&*root.to_string_lossy()), "{keyed}");
        }
        assert!(judged_bodies > 0, "a C11 implementation is declared");
    }

    /// Turns red if a document no implementation names leaves the list, an
    /// implementation is listed otherwise than
    /// `<document> rust <crate> <type> <checkers>` or
    /// `<document> c11 <file> <prefix> <checkers>`, a Rust implementation of a
    /// pure seam is listed without Verus, or a C11 one with it.
    #[test]
    fn the_list_names_each_implementation_and_each_seam_none_implements() {
        let mut both = example();
        let mut entry = c11_example()["implementations"][0].clone();
        entry["seam"] = json!("seams/link_rx.scxml");
        entry["prefix"] = json!("link_rx");
        entry["file"] = json!("cbody/link_rx.c");
        both["implementations"]
            .as_array_mut()
            .expect("a list")
            .push(entry);
        let manifest = parse(&both.to_string()).expect("a manifest");
        let implementations = implementations_of(&manifest);
        let documents = BTreeSet::from([
            "seams/link_ack.scxml".to_string(),
            "seams/link_rx.scxml".to_string(),
            "seams/link_tx.scxml".to_string(),
        ]);
        assert_eq!(
            listing(&documents, &implementations, &BTreeSet::new()),
            [
                "seams/link_ack.scxml",
                "seams/link_rx.scxml c11 cbody/link_rx.c link_rx cbmc",
                "seams/link_tx.scxml rust bodies CopyingLinkTx kani"
            ]
        );
        let pure = BTreeSet::from([
            "seams/link_rx.scxml".to_string(),
            "seams/link_tx.scxml".to_string(),
        ]);
        assert_eq!(
            listing(&documents, &implementations, &pure),
            [
                "seams/link_ack.scxml",
                "seams/link_rx.scxml c11 cbody/link_rx.c link_rx cbmc",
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
            verdicts(
                &kani::read_output(printed),
                &harnesses,
                &Checker::kani(&toolchain::pinned().kani)
            ),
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

    /// Turns red if the declaration of a C11 body is read by a Rust body's
    /// keys, lets through a prefix, a file, a source or a directory the judge
    /// cannot compile with, or holds the header to another seam or limits
    /// than the ones it was generated at.
    #[test]
    fn a_c11_implementation_is_declared_by_its_file_its_prefix_and_its_header() {
        let fixture = Fixture::new();
        assert_eq!(
            fixture.declared(&c11_example()),
            Vec::<String>::new(),
            "the control: the declaration admits the C11 body"
        );
        let declared = implementations_of(&parse(&c11_example().to_string()).expect("a manifest"));
        assert_eq!(
            declared[0].lane,
            Lane::C11 {
                prefix: "link_tx".to_string(),
                sources: Vec::new(),
                include: vec!["cbody/generated".to_string()],
            }
        );
        assert_eq!(declared[0].label(), C_NAME);
        let refused = |change: fn(&mut Value)| {
            let mut manifest = c11_example();
            change(&mut manifest);
            fixture.declared(&manifest)
        };
        assert_eq!(
            refused(|v| v["implementations"][0]["prefix"] = json!("9link")),
            [format!(
                "{C_NAME}: the prefix 9link is no C name, which every name of the seam's header \
                 begins"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["file"] = json!("cbody/link_tx.h")),
            ["cbody/link_tx.h of seams/link_tx.scxml: cbody/link_tx.h is no C file (.c)"]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["sources"] = json!(["cbody/missing.c"])),
            [format!(
                "{C_NAME}: cbody/missing.c of sources: no such C file"
            )]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["include"] = json!(["cbody/link_tx.c"])),
            [format!("{C_NAME}: cbody/link_tx.c is named twice")]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["crate"] = json!("bodies")),
            [format!("{C_NAME}: unknown key crate")]
        );
        assert_eq!(
            refused(|v| v["implementations"][0]["mutants"][0]["from"] = json!("staged.as_slice()")),
            [format!(
                "{C_NAME}: mutant \"the frame is sent, not the copy\": its text is there 0 times"
            )]
        );
        let mut twice = c11_example();
        let entry = twice["implementations"][0].clone();
        twice["implementations"]
            .as_array_mut()
            .expect("a list")
            .push(entry);
        assert_eq!(
            fixture.declared(&twice),
            [format!("{C_NAME}: cbody/link_tx.c is declared twice of it")]
        );
        let mut both = example();
        let entry = c11_example()["implementations"][0].clone();
        both["implementations"]
            .as_array_mut()
            .expect("a list")
            .push(entry);
        assert_eq!(
            fixture.declared(&both),
            Vec::<String>::new(),
            "a Rust body and a C11 body of one seam are each declared"
        );
        let mut limited = c11_example();
        limited["implementations"][0]["limits"] = json!({"frame_max": 2048});
        let found = fixture.declared(&limited);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(&format!(
                "{C_NAME}: {HEADER} is not seams/link_tx.scxml generated at frame_max=2048: "
            )),
            "{found:?}"
        );
        fixture.generate_header(&Limits::parse(["frame_max=2048"]).expect("a limit"));
        assert_eq!(
            fixture.declared(&limited),
            Vec::<String>::new(),
            "the declaration admits a header generated at the limits it names"
        );
    }

    /// Turns red if the schema admits a C11 implementation the judge refuses,
    /// or refuses the one it admits.
    #[test]
    fn the_seams_schema_holds_a_c11_implementation_to_its_keys() {
        let schema = schema();
        let validator = validator(&schema);
        let whole = c11_example();
        assert!(
            validator.validate(&whole).is_ok(),
            "the control manifest must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 7] = [
            ("a C11 body that is no C file", |v| {
                v["implementations"][0]["file"] = json!("cbody/link_tx.rs")
            }),
            ("a header that is no C header", |v| {
                v["implementations"][0]["interface"] = json!("crate::generated::link_tx")
            }),
            ("a prefix that is no C name", |v| {
                v["implementations"][0]["prefix"] = json!("9link")
            }),
            ("a crate of a C11 body", |v| {
                v["implementations"][0]["crate"] = json!("bodies")
            }),
            ("a C11 body of no prefix", |v| {
                v["implementations"][0]
                    .as_object_mut()
                    .expect("an object")
                    .remove("prefix");
            }),
            ("a source that is no C file", |v| {
                v["implementations"][0]["sources"] = json!(["cbody/other.h"])
            }),
            ("sources that are no list", |v| {
                v["implementations"][0]["sources"] = json!("cbody/other.c")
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

    /// Turns red if a run of CBMC is read by the path Kani prints a harness
    /// under, or a harness CBMC did not check is read as held.
    #[test]
    fn a_verdict_of_cbmc_is_read_by_the_name_of_the_harness_function() {
        let mut reading = kani::Reading::default();
        reading.harnesses.insert(
            "sce_seam_proof_init".to_string(),
            kani::Harness {
                verified: Some(true),
                covers: Some((1, 1)),
                ..kani::Harness::default()
            },
        );
        let harnesses = [
            ("sce_seam_proof_init".to_string(), "init".to_string()),
            (
                "sce_seam_proof_operation_tx".to_string(),
                "step tx".to_string(),
            ),
        ];
        assert_eq!(
            verdicts(
                &reading,
                &harnesses,
                &Checker::cbmc(&toolchain::pinned().cbmc)
            ),
            [
                ("init".to_string(), None),
                (
                    "step tx".to_string(),
                    Some("CBMC checked no harness of it".to_string())
                ),
                (
                    "covered".to_string(),
                    Some("not satisfied: sce_seam_proof_operation_tx: not run".to_string())
                ),
            ]
        );
    }
}
