// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of a proofs manifest (docs/adr/0115, D10 and D13; docs/adr/0146,
//! D1): every Rust file with a contract verified by the pinned Verus as the
//! manifest declares.
//!
//! - A file is PROVED when Verus verifies exactly the number of functions the
//!   manifest records, with no error and no warning. A contract that was taken
//!   out leaves fewer.
//! - A proof that cannot fail shows nothing, so each MUTANT is a change of the
//!   code that breaks something a user relies on: it must compile, and Verus must
//!   refuse it.
//! - What is proved is what runs: the file is compiled by the module the
//!   manifest names, and nothing in it is taken on trust (an assumption, an
//!   admitted proof, a body Verus does not read).
//! - A file proved against a specification of its own directory names the
//!   files it INCLUDES (docs/adr/0165, D8): each is a file the proved file
//!   names by `#[path]`, read by Verus with it, laid out as the work tree
//!   holds them, and held to the same rule, nothing in it taken on trust. The
//!   proved file is the crate root Verus reads, as it is of a file that
//!   includes nothing.
//! - A mutant is made in the proved file, or IN one of the files it includes,
//!   which it names: a lemma of a specification is shown to say something by
//!   a change of that specification it refuses, as a contract is by a change
//!   of the code.
//!
//! The manifest is complete over its repository: every file that carries a
//! contract is declared. Its paths are read from the root of the Git work tree
//! that holds the manifest.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

use super::toolchain::{self, VerusPin};
use super::tools::{Surroundings, Tools};
use super::{FormalError, WorkDir};

/// The surface's stability (docs/adr/0146, D5; `SCE_WIRE_CONTRACTS.md`), which the
/// header of `schemas/sce-formal-proofs.v1.schema.json` repeats.
pub const PROOFS_SCHEMA_STATUS: &str = "pre-release";

const PROOF_KEYS: &[&str] = &["file", "compiled_by", "decision", "verified", "mutants"];
/// What an entry may name besides: the specification files its file
/// includes, and the obligations it discharges (read by
/// `super::discharges`).
const OPTIONAL_PROOF_KEYS: &[&str] = &["includes", "discharges"];
const MUTANT_KEYS: &[&str] = &["breaks", "from", "to"];
/// What a mutant may name besides: the included file it is made in.
const OPTIONAL_MUTANT_KEYS: &[&str] = &["in"];

/// A proofs manifest, as `schemas/sce-formal-proofs.v1.schema.json` describes it.
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub v: Option<Value>,
    #[serde(default)]
    pub proofs: Vec<BTreeMap<String, Value>>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// One declared proof, read from its entry once the declaration holds.
#[derive(Debug, Clone)]
pub struct Proof {
    pub file: String,
    pub verified: u64,
    pub mutants: Vec<Mutant>,
    /// The specification files the proved file includes by `#[path]`, from the
    /// work tree's root.
    pub includes: Vec<String>,
}

/// One change of a proved file, or of a file it includes, that Verus must
/// refuse.
#[derive(Debug, Clone)]
pub struct Mutant {
    pub breaks: String,
    pub from: String,
    pub to: String,
    /// The included file the change is made in, from the work tree's root;
    /// None for the proved file.
    pub within: Option<String>,
}

/// What makes Verus take something on trust.
static TRUSTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(assume|admit|assume_specification|external_body|external_fn_specification|external_type_specification|external_trait_specification|axiom)\b|verifier::external|exec_allows_no_decreases_clause",
    )
    .expect("a valid expression")
});
static RESULTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"verification results:: (\d+) verified, (\d+) errors").expect("a valid expression")
});
static WARNING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(warning|WARNING)").expect("a valid expression"));
/// A `#[path = "..."]` attribute, and the path it names.
static PATH_ATTRIBUTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"#\[path\s*=\s*"([^"]+)"\s*\]"#).expect("a valid expression"));
static JOBSERVER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"--jobserver-(?:auth|fds)=(\d+),(\d+)").expect("a valid expression")
});
/// The variables rustc looks for a jobserver in, in the order it reads them.
const JOBSERVER_VARIABLES: &[&str] = &["CARGO_MAKEFLAGS", "MAKEFLAGS", "MFLAGS"];

/// One run of a proof: the change a mutant makes (None for the proof as it
/// stands), the proved file's text, and an included file's path and text where
/// the change is made in it.
type Attempt = (Option<String>, String, Option<(String, String)>);

/// Read a manifest's text.
pub fn parse(text: &str) -> Result<Manifest, String> {
    serde_json::from_str(text).map_err(|e| format!("not a proofs manifest: {e}"))
}

fn text_of(entry: &BTreeMap<String, Value>, key: &str) -> Option<String> {
    entry.get(key).and_then(Value::as_str).map(str::to_string)
}

/// The specification files an entry includes, as it lists them.
fn includes_of(entry: &BTreeMap<String, Value>) -> Vec<String> {
    entry
        .get("includes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// The lines of `text` that make Verus take something on trust, each named as
/// a line of `name`.
pub(super) fn taken_on_trust(name: &str, text: &str) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| TRUSTED.is_match(line.split("//").next().unwrap_or("")))
        .map(|(at, line)| format!("{name}:{}: taken on trust: {}", at + 1, line.trim()))
        .collect()
}

/// `path` with each `.` and `..` taken out, as a path from the work tree's root.
fn lexically_normal(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            _ => {}
        }
    }
    parts.join("/")
}

/// The files `file` names by `#[path]` in its code, `text`, each from the work
/// tree's root: Rust reads such a path from the directory of the file that
/// names it.
pub fn named_by_path(file: &str, text: &str) -> BTreeSet<String> {
    let directory = Path::new(file).parent().unwrap_or(Path::new(""));
    text.lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .flat_map(|code| PATH_ATTRIBUTE.captures_iter(code))
        .map(|found| lexically_normal(&directory.join(&found[1])))
        .collect()
}

/// The counts of the line of results Verus printed in `output`: the
/// functions it verified and the errors it found; None where it printed no
/// such line, so it judged nothing. The judge of a seam's Verus
/// specification reads it (`super::seam_verus`), which only a native build
/// holds.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn results(output: &str) -> Option<(u64, u64)> {
    let found = RESULTS.captures(output)?;
    Some((
        found[1].parse().unwrap_or(0),
        found[2].parse().unwrap_or(u64::MAX),
    ))
}

/// Whether Verus warned of anything in `output`, read as [`results`] is.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn warned(output: &str) -> bool {
    WARNING.is_match(output)
}

/// What is wrong with a run of a proof that must hold, or None.
pub fn judged(output: &str, status: i32, verified: u64) -> Option<String> {
    let Some(found) = RESULTS.captures(output) else {
        return Some("Verus judged nothing: the file does not compile".to_string());
    };
    let errors: u64 = found[2].parse().unwrap_or(u64::MAX);
    if errors != 0 || status != 0 {
        return Some(format!("{} error(s)", &found[2]));
    }
    if found[1].parse::<u64>().ok() != Some(verified) {
        return Some(format!(
            "{} verified where {verified} are recorded",
            &found[1]
        ));
    }
    if WARNING.is_match(output) {
        return Some("a warning".to_string());
    }
    None
}

/// What is wrong with a run of a mutant, which must be refused, or None.
pub fn mutant_judged(output: &str) -> Option<String> {
    let Some(found) = RESULTS.captures(output) else {
        return Some("Verus judged nothing: the mutant does not compile".to_string());
    };
    (&found[2] == "0")
        .then(|| "the proof holds of it, so it says nothing of what the mutant breaks".to_string())
}

/// What the manifest and the files it declares get wrong, with no Verus.
pub fn declared(manifest: &Manifest, root: &Path, contracted: &[String]) -> Vec<String> {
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
    for entry in &manifest.proofs {
        let name = text_of(entry, "file").unwrap_or_else(|| "?".to_string());
        for key in PROOF_KEYS {
            if !entry.contains_key(*key) {
                problems.push(format!("{name}: missing key {key}"));
            }
        }
        for key in entry.keys() {
            if !PROOF_KEYS.contains(&key.as_str()) && !OPTIONAL_PROOF_KEYS.contains(&key.as_str()) {
                problems.push(format!("{name}: unknown key {key}"));
            }
        }
        if entry.get("includes").is_some_and(|listed| {
            !listed
                .as_array()
                .is_some_and(|paths| !paths.is_empty() && paths.iter().all(Value::is_string))
        }) {
            problems.push(format!("{name}: includes is a list of paths"));
        }
        if entry.get("verified").is_some_and(|v| v.as_u64().is_none()) {
            problems.push(format!("{name}: verified is a count"));
        }
        let path = root.join(&name);
        let Ok(text) = std::fs::read_to_string(&path) else {
            problems.push(format!("{name}: no such file"));
            continue;
        };
        problems.extend(taken_on_trust(&name, &text));
        let named = named_by_path(&name, &text);
        let includes = includes_of(entry);
        for include in &includes {
            let Ok(included) = std::fs::read_to_string(root.join(include)) else {
                problems.push(format!(
                    "{name}: includes {include}, and there is no such file"
                ));
                continue;
            };
            problems.extend(taken_on_trust(include, &included));
            if !named.contains(include) {
                problems.push(format!(
                    "{name}: includes {include}, and does not name it by #[path], so Verus does not read it"
                ));
            }
        }
        for path in named.iter().filter(|path| !includes.contains(*path)) {
            problems.push(format!(
                "{name}: names {path} by #[path], and does not include it, so the proof is read without it"
            ));
        }
        let compiled_by = text_of(entry, "compiled_by").unwrap_or_default();
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let declares = Regex::new(&format!(
            r"(?m)^\s*(pub(\([a-z]+\))? )?mod {};",
            regex::escape(&stem)
        ))
        .expect("a valid expression");
        let module = std::fs::read_to_string(root.join(&compiled_by)).unwrap_or_default();
        if compiled_by.is_empty() || !declares.is_match(&module) {
            problems.push(format!(
                "{name}: {compiled_by} does not compile it, so the proof is of nothing that runs"
            ));
        }
        let mutants = entry
            .get("mutants")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if mutants.is_empty() {
            problems.push(format!(
                "{name}: no mutant, so nothing shows that the proof can fail"
            ));
        }
        for mutant in &mutants {
            let mut keys: Vec<String> = mutant
                .as_object()
                .map(|o| o.keys().cloned().collect())
                .unwrap_or_default();
            keys.sort();
            let whole = MUTANT_KEYS.iter().all(|key| keys.iter().any(|k| k == key))
                && keys.iter().all(|k| {
                    MUTANT_KEYS.contains(&k.as_str()) || OPTIONAL_MUTANT_KEYS.contains(&k.as_str())
                });
            if !whole {
                problems.push(format!("{name}: a mutant has the keys {keys:?}"));
                continue;
            }
            let field = |key: &str| mutant[key].as_str().unwrap_or("").to_string();
            let (breaks, from, to) = (field("breaks"), field("from"), field("to"));
            let changed = match mutant.get("in") {
                None => text.clone(),
                Some(within) => {
                    let Some(include) = within
                        .as_str()
                        .filter(|path| includes.iter().any(|i| i.as_str() == *path))
                    else {
                        problems.push(format!(
                            "{name}: mutant \"{breaks}\": is made in {within}, which the entry does not include"
                        ));
                        continue;
                    };
                    std::fs::read_to_string(root.join(include)).unwrap_or_default()
                }
            };
            let times = changed.matches(from.as_str()).count();
            if from.is_empty() || times != 1 {
                problems.push(format!(
                    "{name}: mutant \"{breaks}\": its text is there {times} times"
                ));
            }
            if from == to {
                problems.push(format!("{name}: mutant \"{breaks}\": changes nothing"));
            }
        }
    }
    let names: Vec<String> = manifest
        .proofs
        .iter()
        .filter_map(|entry| text_of(entry, "file"))
        .collect();
    for name in contracted {
        if !names.contains(name) {
            problems.push(format!(
                "{name}: carries a contract, and the manifest does not declare it"
            ));
        }
    }
    problems
}

/// The root of the Git work tree that holds `manifest`, which a proofs manifest's
/// paths are read from.
pub fn root_of(manifest: &Path) -> Result<PathBuf, FormalError> {
    super::work_tree_root(manifest, "a proofs manifest")
}

/// What a file that carries a contract Verus reads holds: the attribute its contracts stand
/// under. Spelled in two halves, so this judge's own source, which names it, is not one.
const CONTRACT_MARK: &str = concat!("cfg_attr(verus", "_only");

/// Every Rust file of the work tree at `root` that Verus would read a contract of.
pub fn contracted_files(root: &Path) -> Result<Vec<String>, FormalError> {
    let ran = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["grep", "-l", "--untracked", CONTRACT_MARK, "--", "*.rs"])
        .output()
        .map_err(|e| FormalError::ToolUnavailable {
            tool: "git".to_string(),
            detail: format!("cannot run git grep in {}: {e}", root.display()),
        })?;
    match ran.status.code() {
        Some(0) | Some(1) => Ok(String::from_utf8_lossy(&ran.stdout)
            .split_whitespace()
            .map(str::to_string)
            .collect()),
        _ => Err(FormalError::ToolUnavailable {
            tool: "git".to_string(),
            detail: format!("git grep: {}", String::from_utf8_lossy(&ran.stderr).trim()),
        }),
    }
}

fn descriptor_is_open(fd: u32) -> bool {
    Path::new(&format!("/proc/self/fd/{fd}")).exists()
}

/// The jobserver variables of `environ` as Verus is to see them: a pair of
/// descriptors that is open here is kept, since the child inherits it, and one
/// that is not is taken out, since no child can inherit what this process does
/// not hold; rustc inside Verus would warn that the build is misconfigured, and
/// Verus reports that warning as an internal error. A jobserver named by a fifo
/// needs no descriptor and is left as it is.
pub fn jobserver_handoff(
    environ: &[(String, String)],
    is_open: impl Fn(u32) -> bool,
) -> Vec<(String, String)> {
    environ
        .iter()
        .filter(|(name, _)| JOBSERVER_VARIABLES.contains(&name.as_str()))
        .map(|(name, value)| {
            let kept = JOBSERVER.replace_all(value, |found: &regex::Captures<'_>| {
                let open = [&found[1], &found[2]]
                    .iter()
                    .all(|fd| fd.parse().is_ok_and(&is_open));
                if open {
                    found[0].to_string()
                } else {
                    String::new()
                }
            });
            (name.clone(), kept.into_owned())
        })
        .collect()
}

/// Run the Verus at `tool` on the crate root `file` in `given`, from the file's
/// directory, and answer its exit status and everything it printed. The caller's
/// jobserver is handed on where the run is given the caller's surroundings, and is
/// no part of closed ones.
pub(super) fn run_verus(
    tool: &Path,
    file: &Path,
    given: &Surroundings,
) -> Result<(i32, String), FormalError> {
    let mut command = Command::new(tool);
    command
        .arg("--crate-type=lib")
        .arg(file)
        .current_dir(file.parent().unwrap_or(Path::new(".")));
    given.give(&mut command);
    if !given.are_closed() {
        let environ: Vec<(String, String)> = std::env::vars().collect();
        for (name, value) in jobserver_handoff(&environ, descriptor_is_open) {
            command.env(name, value);
        }
    }
    let ran = command.output().map_err(|e| FormalError::ToolUnavailable {
        tool: "Verus".to_string(),
        detail: format!("cannot run {}: {e}", tool.display()),
    })?;
    Ok((
        ran.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ),
    ))
}

/// Where the whole output of each Verus run is kept: `formal/verus` under the
/// build's target directory, the one `CARGO_TARGET_DIR` names, or the work
/// tree's `target` where it names none.
pub fn log_dir(root: &Path, target: Option<&std::ffi::OsStr>) -> PathBuf {
    super::log_dir_of(root, target, "verus")
}

/// The file the whole output of one run of `file`'s proof is kept in, at the
/// proved file's path under `dir`: `<file>.log` for the proof as it stands,
/// and `<file>-<n>.log` for its `n`th mutant, counted from 1.
pub fn log_path(dir: &Path, file: &str, mutant: Option<usize>) -> PathBuf {
    match mutant {
        None => dir.join(format!("{file}.log")),
        Some(n) => dir.join(format!("{file}-{n}.log")),
    }
}

/// Write `output` whole to `path`, its directory made: a judgment is read
/// from the evidence it was made on, not from the tail a report shows.
pub fn keep(path: &Path, output: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, output)
}

/// Lay out in `dir` what Verus reads of `proof`: the proved file, holding
/// `text`, and each file it includes, copied from the work tree at `root`, each
/// at the path it has in the work tree, so that every `#[path]` of the proved
/// file reaches the file it names. Answers where the proved file is.
pub fn staged(dir: &Path, root: &Path, proof: &Proof, text: &str) -> std::io::Result<PathBuf> {
    staged_changed(dir, root, proof, text, None)
}

/// [`staged`], with the included file `changed` names holding the text it
/// gives in place of what the work tree holds: the layout a mutant made in a
/// specification is read in.
pub fn staged_changed(
    dir: &Path,
    root: &Path,
    proof: &Proof,
    text: &str,
    changed: Option<(&str, &str)>,
) -> std::io::Result<PathBuf> {
    let put = |path: &str, text: &str| -> std::io::Result<PathBuf> {
        let target = dir.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, text)?;
        Ok(target)
    };
    for include in &proof.includes {
        match changed {
            Some((path, held)) if path == include => put(include, held)?,
            _ => put(include, &std::fs::read_to_string(root.join(include))?)?,
        };
    }
    put(&proof.file, text)
}

fn proofs_of(manifest: &Manifest) -> Vec<Proof> {
    manifest
        .proofs
        .iter()
        .map(|entry| Proof {
            file: text_of(entry, "file").unwrap_or_default(),
            verified: entry.get("verified").and_then(Value::as_u64).unwrap_or(0),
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
            includes: includes_of(entry),
        })
        .collect()
}

/// Check every proof `manifest_path` declares. Each run's line goes to `report`
/// as it is judged.
pub fn check(
    manifest_path: &Path,
    report: &mut super::models::Report<'_>,
) -> Result<(), FormalError> {
    let shown = manifest_path.display().to_string();
    let text = std::fs::read_to_string(manifest_path).map_err(|e| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![format!("cannot be read: {e}")],
    })?;
    let manifest = parse(&text).map_err(|problem| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![problem],
    })?;
    let root = root_of(manifest_path)?;
    let problems = declared(&manifest, &root, &contracted_files(&root)?);
    if !problems.is_empty() {
        for problem in &problems {
            (report.out)(&format!("FAIL {problem}"));
        }
        return Err(FormalError::Declaration {
            manifest: shown,
            problems,
        });
    }
    let pin: VerusPin = toolchain::pinned().verus;
    let tools = Tools::of_the_account()?;
    let tool = toolchain::admitted_verus(&tools, &pin)?;
    let mut failures = Vec::new();
    let mut runs = 0usize;
    let logs = log_dir(&root, std::env::var_os("CARGO_TARGET_DIR").as_deref());
    for proof in proofs_of(&manifest) {
        let source = root.join(&proof.file);
        let name = source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let body = std::fs::read_to_string(&source).map_err(|e| FormalError::Declaration {
            manifest: shown.clone(),
            problems: vec![format!("{}: cannot be read: {e}", proof.file)],
        })?;
        let scratch = WorkDir::new("verus-proof")?;
        let given = tools.surroundings(scratch.path())?;
        let mut attempts: Vec<Attempt> = vec![(None, body.clone(), None)];
        for mutant in &proof.mutants {
            let attempt = match &mutant.within {
                None => (
                    Some(mutant.breaks.clone()),
                    body.replacen(&mutant.from, &mutant.to, 1),
                    None,
                ),
                Some(include) => {
                    let held = std::fs::read_to_string(root.join(include)).map_err(|e| {
                        FormalError::Declaration {
                            manifest: shown.clone(),
                            problems: vec![format!("{include}: cannot be read: {e}")],
                        }
                    })?;
                    (
                        Some(mutant.breaks.clone()),
                        body.clone(),
                        Some((include.clone(), held.replacen(&mutant.from, &mutant.to, 1))),
                    )
                }
            };
            attempts.push(attempt);
        }
        for (run, (breaks, text, changed)) in attempts.into_iter().enumerate() {
            runs += 1;
            let changed = changed
                .as_ref()
                .map(|(path, held)| (path.as_str(), held.as_str()));
            let copy =
                staged_changed(scratch.path(), &root, &proof, &text, changed).map_err(|e| {
                    FormalError::ToolUnavailable {
                        tool: "a working directory".to_string(),
                        detail: format!(
                            "cannot lay {} and what it includes out in {}: {e}",
                            proof.file,
                            scratch.path().display()
                        ),
                    }
                })?;
            let (status, output) = run_verus(&tool, &copy, &given)?;
            let kept = log_path(&logs, &proof.file, (run > 0).then_some(run));
            keep(&kept, &output).map_err(|e| FormalError::ToolUnavailable {
                tool: "a working directory".to_string(),
                detail: format!("cannot keep the output of Verus in {}: {e}", kept.display()),
            })?;
            let (what, wrong) = match &breaks {
                None => (
                    format!("{name}: {} verified", proof.verified),
                    judged(&output, status, proof.verified),
                ),
                Some(breaks) => (format!("{name}: refused: {breaks}"), mutant_judged(&output)),
            };
            match &wrong {
                None => (report.out)(&format!("ok   {what}")),
                Some(why) => {
                    (report.out)(&format!("FAIL {what}: {why}"));
                    let lines: Vec<&str> = output.lines().collect();
                    (report.detail)(&format!(
                        "the whole output: {}\n{}",
                        kept.display(),
                        lines[lines.len().saturating_sub(30)..].join("\n")
                    ));
                    failures.push(format!("{what}: {why}"));
                }
            }
        }
    }
    if !failures.is_empty() {
        return Err(FormalError::Verdict {
            manifest: shown,
            runs,
            failures,
        });
    }
    (report.out)("every proof is as declared");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const BODY: &str = "pub fn f(x: u8) -> u8 {\n    x + 1\n}\n";

    struct Fixture {
        dir: WorkDir,
    }

    impl Fixture {
        fn new() -> Self {
            let fixture = Self {
                dir: WorkDir::new("test-proofs").expect("a working directory"),
            };
            std::fs::create_dir_all(fixture.root().join("src")).expect("src");
            fixture.put("src/lib.rs", "pub mod core;\n");
            fixture.put("src/core.rs", BODY);
            fixture
        }

        fn root(&self) -> &Path {
            self.dir.path()
        }

        fn put(&self, name: &str, text: &str) {
            std::fs::write(self.root().join(name), text).expect("written");
        }

        fn manifest(&self) -> Value {
            json!({"v": 1, "proofs": [{
                "file": "src/core.rs", "compiled_by": "src/lib.rs", "decision": "docs/adr/0115", "verified": 1,
                "mutants": [{"breaks": "it adds nothing", "from": "x + 1", "to": "x"}],
            }]})
        }

        fn declared(&self, manifest: &Value, contracted: &[&str]) -> Vec<String> {
            let contracted: Vec<String> = contracted.iter().map(|s| s.to_string()).collect();
            declared(
                &serde_json::from_value(manifest.clone()).expect("a manifest"),
                self.root(),
                &contracted,
            )
        }

        fn finds(&self, manifest: &Value, needle: &str) -> bool {
            self.declared(manifest, &["src/core.rs"])
                .iter()
                .any(|p| p.contains(needle))
        }
    }

    #[test]
    fn a_whole_declaration_is_clean() {
        let f = Fixture::new();
        assert_eq!(
            f.declared(&f.manifest(), &["src/core.rs"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_file_with_a_contract_nobody_declared_is_found() {
        let f = Fixture::new();
        assert!(f
            .declared(&f.manifest(), &["src/core.rs", "src/other.rs"])
            .iter()
            .any(|p| p.contains("src/other.rs")));
    }

    #[test]
    fn a_tool_named_in_the_manifest_is_refused() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["verus"] = json!({"version": "0"});
        assert!(f.finds(&manifest, "pinned by the judge"));
    }

    #[test]
    fn what_is_taken_on_trust_is_found() {
        let f = Fixture::new();
        for line in [
            "    assume(x < 255);",
            "#[verifier::external_body]",
            "    admit();",
        ] {
            f.put(
                "src/core.rs",
                &format!("{BODY}// assume nothing here\n{line}\n"),
            );
            let found: Vec<String> = f
                .declared(&f.manifest(), &["src/core.rs"])
                .into_iter()
                .filter(|p| p.contains("taken on trust"))
                .collect();
            assert_eq!(found.len(), 1, "{line}: {found:?}");
        }
    }

    #[test]
    fn a_proof_of_a_file_nothing_compiles_is_found() {
        let f = Fixture::new();
        f.put("src/lib.rs", "pub mod other;\n");
        assert!(f.finds(&f.manifest(), "does not compile it"));
    }

    #[test]
    fn a_proof_with_no_mutant_is_found() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["proofs"][0]["mutants"] = json!([]);
        assert!(f.finds(&manifest, "no mutant"));
    }

    #[test]
    fn a_mutant_whose_text_is_not_there_once_is_found() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["proofs"][0]["mutants"][0]["from"] = json!("x * 2");
        assert!(f.finds(&manifest, "its text is there 0 times"));
        manifest["proofs"][0]["mutants"][0]["from"] = json!("x");
        assert!(f.finds(&manifest, "times"));
    }

    #[test]
    fn a_mutant_that_changes_nothing_is_found() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["proofs"][0]["mutants"][0]["to"] = json!("x + 1");
        assert!(f.finds(&manifest, "changes nothing"));
    }

    #[test]
    fn a_missing_or_unknown_key_is_found() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["proofs"][0]
            .as_object_mut()
            .expect("an entry")
            .remove("decision");
        manifest["proofs"][0]["owner"] = json!("x");
        assert!(f.finds(&manifest, "missing key decision"));
        assert!(f.finds(&manifest, "unknown key owner"));
    }

    /// The fixture's file, proved against a specification it includes.
    fn including(f: &Fixture) -> Value {
        std::fs::create_dir_all(f.root().join("spec")).expect("spec");
        f.put("spec/order.rs", "pub fn order() {}\n");
        f.put(
            "src/core.rs",
            &format!("#[cfg(verus_only)]\n#[path = \"../spec/order.rs\"]\npub mod spec;\n{BODY}"),
        );
        let mut manifest = f.manifest();
        manifest["proofs"][0]["includes"] = json!(["spec/order.rs"]);
        manifest
    }

    #[test]
    fn a_proof_that_includes_what_it_names_by_path_is_clean() {
        let f = Fixture::new();
        let manifest = including(&f);
        assert_eq!(
            f.declared(&manifest, &["src/core.rs"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_include_the_file_does_not_name_is_found() {
        let f = Fixture::new();
        let mut manifest = including(&f);
        f.put("spec/other.rs", "pub fn other() {}\n");
        manifest["proofs"][0]["includes"] = json!(["spec/order.rs", "spec/other.rs"]);
        assert!(f.finds(&manifest, "includes spec/other.rs, and does not name it"));
    }

    #[test]
    fn a_file_named_by_path_and_not_included_is_found() {
        let f = Fixture::new();
        let mut manifest = including(&f);
        manifest["proofs"][0]
            .as_object_mut()
            .expect("an entry")
            .remove("includes");
        assert!(f.finds(
            &manifest,
            "names spec/order.rs by #[path], and does not include it"
        ));
    }

    #[test]
    fn an_include_that_is_not_there_or_takes_something_on_trust_is_found() {
        let f = Fixture::new();
        let manifest = including(&f);
        f.put("spec/order.rs", "pub fn order() {}\n    admit();\n");
        assert!(f.finds(&manifest, "spec/order.rs:2: taken on trust"));
        std::fs::remove_file(f.root().join("spec/order.rs")).expect("removed");
        assert!(f.finds(
            &manifest,
            "includes spec/order.rs, and there is no such file"
        ));
    }

    #[test]
    fn a_mutant_made_in_an_included_file_is_read_in_it() {
        let f = Fixture::new();
        let mut manifest = including(&f);
        manifest["proofs"][0]["mutants"] = json!([{
            "breaks": "the order is another", "in": "spec/order.rs",
            "from": "pub fn order() {}", "to": "pub fn order() { }",
        }]);
        assert_eq!(
            f.declared(&manifest, &["src/core.rs"]),
            Vec::<String>::new()
        );
        manifest["proofs"][0]["mutants"][0]["from"] = json!("x + 1");
        assert!(f.finds(&manifest, "its text is there 0 times"));
        manifest["proofs"][0]["mutants"][0]["in"] = json!("spec/other.rs");
        assert!(f.finds(&manifest, "which the entry does not include"));
        manifest["proofs"][0]["mutants"][0]["within"] = json!("spec/order.rs");
        assert!(f.finds(&manifest, "a mutant has the keys"));
    }

    #[test]
    fn includes_that_are_no_list_of_paths_are_found() {
        let f = Fixture::new();
        let mut manifest = including(&f);
        manifest["proofs"][0]["includes"] = json!("spec/order.rs");
        assert!(f.finds(&manifest, "includes is a list of paths"));
        manifest["proofs"][0]["includes"] = json!([]);
        assert!(f.finds(&manifest, "includes is a list of paths"));
    }

    #[test]
    fn a_path_is_read_from_the_directory_of_the_file_that_names_it() {
        let named = named_by_path(
            "backends/rust/portable-bytes/src/compare/scalar.rs",
            "#[path = \"../../../formal-spec/compare.rs\"]\n// #[path = \"gone.rs\"]\n",
        );
        assert_eq!(
            named.into_iter().collect::<Vec<_>>(),
            vec!["backends/rust/formal-spec/compare.rs".to_string()]
        );
    }

    #[test]
    fn a_proof_judged_by_its_results() {
        assert_eq!(
            judged("verification results:: 11 verified, 0 errors", 0, 11),
            None
        );
        assert!(judged("verification results:: 10 verified, 0 errors", 0, 11).is_some());
        assert!(judged("verification results:: 11 verified, 1 errors", 1, 11).is_some());
        assert!(judged(
            "warning: unused\nverification results:: 11 verified, 0 errors",
            0,
            11
        )
        .is_some());
        assert!(judged("error[E0425]", 1, 11).is_some());
    }

    #[test]
    fn the_whole_output_of_each_run_is_kept_where_the_report_names_it() {
        let root = Path::new("/work");
        let logs = log_dir(root, None);
        assert_eq!(logs, PathBuf::from("/work/target/formal/verus"));
        assert_eq!(
            log_dir(root, Some(std::ffi::OsStr::new("/built"))),
            PathBuf::from("/built/formal/verus")
        );
        assert_eq!(
            log_path(&logs, "src/graph/core.rs", None),
            PathBuf::from("/work/target/formal/verus/src/graph/core.rs.log")
        );
        assert_eq!(
            log_path(&logs, "src/graph/core.rs", Some(3)),
            PathBuf::from("/work/target/formal/verus/src/graph/core.rs-3.log")
        );
        let dir = WorkDir::new("test-proof-logs").expect("a working directory");
        let kept = log_path(&log_dir(dir.path(), None), "src/core.rs", Some(1));
        let output = (0..100).map(|n| format!("line {n}\n")).collect::<String>();
        keep(&kept, &output).expect("kept");
        assert_eq!(std::fs::read_to_string(&kept).expect("read back"), output);
    }

    #[test]
    fn a_mutant_must_be_refused() {
        assert_eq!(
            mutant_judged("verification results:: 10 verified, 1 errors"),
            None
        );
        assert!(mutant_judged("verification results:: 11 verified, 0 errors").is_some());
        assert!(mutant_judged("error: expected expression").is_some());
    }

    #[test]
    fn a_jobserver_reaches_verus_whole_or_not_at_all() {
        let environ = vec![
            (
                "MAKEFLAGS".to_string(),
                "-j4 --jobserver-auth=3,4".to_string(),
            ),
            (
                "CARGO_MAKEFLAGS".to_string(),
                "--jobserver-fds=8,9 -j".to_string(),
            ),
            (
                "MFLAGS".to_string(),
                "--jobserver-auth=fifo:/tmp/js".to_string(),
            ),
            ("PATH".to_string(), "/bin".to_string()),
        ];
        let handed: BTreeMap<String, String> = jobserver_handoff(&environ, |fd| fd == 3 || fd == 4)
            .into_iter()
            .collect();
        assert_eq!(handed["MAKEFLAGS"], "-j4 --jobserver-auth=3,4");
        assert_eq!(handed["CARGO_MAKEFLAGS"], " -j");
        assert_eq!(handed["MFLAGS"], "--jobserver-auth=fifo:/tmp/js");
        assert!(!handed.contains_key("PATH"));
    }

    #[test]
    fn the_status_of_the_surface_is_the_schemas() {
        let schema: Value = serde_json::from_str(include_str!(
            "../../../../../schemas/sce-formal-proofs.v1.schema.json"
        ))
        .expect("the schema is JSON");
        assert_eq!(
            schema["x-sce-schema-status"],
            Value::from(PROOFS_SCHEMA_STATUS)
        );
    }
}
