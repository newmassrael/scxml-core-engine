// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The formal judges of ADR 0115, as one command of the code generator
//! (docs/adr/0146): `sce-codegen formal models`, `theorems`, `proofs`,
//! `traces`, `properties`, `paths`, `schedules`, `obligations`, `discharges`, `allowlist`,
//! `grandfather`, `judge`, `discharge`, `toolchain` and `install`, run by any
//! repository on a manifest or the documents it is given, this one included.
//!
//! - [`toolchain`]: the tools the judges run, pinned by the judge and compiled
//!   into it (ADR 0146, D3), and how each is fetched and admitted by its digest.
//! - [`tools`]: where the tools of the judge of seams are kept, the account's or
//!   the ones a run declares as its inputs, and what a run of one is given of the
//!   machine it runs on (docs/adr/0238, D3).
//! - [`tlc`]: the one runner of TLC every level uses (ADR 0146, D4).
//! - [`apalache`]: the one runner of Apalache (ADR 0115, D3; ADR 0146, D4).
//! - [`models`]: the judge of a models manifest (ADR 0115, D5 and D9).
//! - [`units`]: the units of that judgement, each with what the judge reads
//!   when it judges it and the key of that, which `formal models --list`
//!   prints and `--unit` judges by (ADR 0226).
//! - [`inductive`]: the inductive invariants a models manifest declares, and
//!   their judgement for every length of execution (ADR 0115, D3).
//! - [`houdini`]: the largest inductive subset of a model's candidate
//!   invariants, found by Houdini and recorded in the manifest (ADR 0156, D9).
//! - [`theorems`]: the theorems a models manifest declares, each proved by
//!   TLAPS for every size, and what the judge refuses of them before tlapm
//!   runs (ADR 0179, D3 and D4).
//! - [`tlaps_skeleton`]: the skeleton of a theorem's proof, one module per
//!   action, printed from its declaration (ADR 0179, D2).
//! - [`tlaps`]: the one runner of TLAPS, and the judge of the theorems a
//!   models manifest declares: `sce-codegen formal theorems` (ADR 0179, D4
//!   and D5).
//! - [`proofs`]: the judge of a proofs manifest, by Verus (ADR 0115, D10 and D13).
//! - [`kani`]: the one runner of Kani, and the reading of what it prints
//!   (docs/adr/0170, D4 and D6).
//! - [`cbmc`]: the one runner of CBMC on a C11 body and its harness, and the
//!   reading of what it prints into Kani's reading of a harness
//!   (docs/adr/0170, the amendment of order step 4).
//! - `seams` (a native build's, as are `seam_rule`, `seam_verus` and
//!   `seam_rule_c11`): the judge of a seams manifest, every implementation
//!   of a seam read against the completeness condition and proved by its
//!   generated harness: `sce-codegen formal seams` (docs/adr/0170, D5 and
//!   D6).
//! - [`isolation`]: the judge of what changes a check, commit by commit over
//!   the ranges it is given (ADR 0115, D11).
//! - [`iteration`]: the folds the semantics computes with, one module in a
//!   text for the checkers and a text for the prover (docs/adr/0179).
//! - [`document_model`]: the model of one document over Appendix D, which
//!   `sce-codegen model` writes (ADR 0115, D7).
//! - [`seam_model`]: the contract module of a seam, its promise as a TLA+
//!   module whose reachable states TLC writes as a harness's table
//!   (docs/adr/0170, D4).
//! - `seam_rule`: the completeness condition of a seam's Rust body, read
//!   of the crate as the toolchain expands it (docs/adr/0170, D5).
//! - `seam_verus`: the Verus half of that judge, the body of a pure seam
//!   verified against the specification written of its contracts
//!   (docs/adr/0170, D4, and the amendment in order step 7).
//! - `seam_rule_c11`: the completeness condition of a seam's C11 body, read
//!   of the goto program CBMC checks (docs/adr/0170, D5, and the amendment of
//!   order step 4).
//! - [`document_jani`]: the same document's second encoding, a JANI model
//!   Storm reads, written from the same tables (ADR 0119, D2).
//! - [`tla_value`]: the values of TLA+ as TLC prints them, read into one
//!   form, so that states of the two encodings are compared by value.
//! - [`tla_lex`]: the words of a TLA+ module the judge of theorems reads: the
//!   names it defines and declares, the modules it reads, and what it takes on
//!   trust (ADR 0179, D3 and D4); and, of them, what the judge of an event run
//!   holds a map's names to (ADR 0211, D9).
//! - [`tla_print`]: the one printed form of each construct the judge writes
//!   into a module for TLAPS (ADR 0179, D2).
//! - [`storm`]: the one runner of Storm, and the state space it exports.
//! - [`quantities`]: the judge of a quantities manifest, each JANI model held
//!   to the TLA+ model of its document (ADR 0119, D4).
//! - [`properties`]: the properties of one machine and their observers over
//!   that model, with the runs that judge them (ADR 0115, D15), and the
//!   refinement of a promise module they may declare (ADR 0156, D6).
//! - [`verdicts`]: the judge of those properties, and the record of its
//!   verdicts by the digests of what it judged (ADR 0115, D15).
//! - [`behaviour`]: a behaviour TLC reports of those properties, read back as
//!   the scenario every lane replays (ADR 0115, D15 and D8's converse).
//! - [`replay`]: the judge of a lane's replay of a scenario: the run the lane
//!   made is the run the model made (ADR 0115, D8's converse).
//! - [`coverage`]: the machine altered in each way of a closed list, and the
//!   properties that notice each alteration (ADR 0115, D15).
//! - [`paths`]: the paths of one machine's model chosen as its tests, one
//!   shortest path per row of its table not taken already, written as the
//!   scenarios every lane replays, and a suite that runs none refused
//!   (ADR 0156, D16).
//! - [`traces`]: the judge of a traces manifest, every recorded run of the code
//!   a behaviour of its model (ADR 0115, D4 and D8), every run seen from
//!   outside the observations of one (ADR 0190), and every event run of code
//!   that is no document's a behaviour of a model a person wrote, through the
//!   map its repository writes (ADR 0211, D9).
//! - [`event_run`]: the event run, what a recorder kept of a run of code that
//!   is no document's, as JSON Lines the judge writes into a trace module by
//!   their structure (ADR 0211, D8).
//! - [`observed`]: the trace module of a run seen from outside, and the values
//!   its observations are as the model holds them (ADR 0190, D2 to D6).
//! - [`snowcat`]: the types of Apalache's type system as a module's
//!   annotations write them, by which the judge writes a value as Apalache
//!   reads it.
//! - [`witness`]: the behaviour TLC printed of a run it accepts, written as
//!   the module in which Apalache validates it (ADR 0156, D17).
//! - [`schedules`]: the judge of a simulation host's schedules, the door of
//!   each run a behaviour of the promise it is held to (ADR 0178, D7).
//! - [`outside`]: the events a manifest states may come from outside a
//!   document's generated model, read and given to TLC once for every judge.
//! - [`signals`]: the signal that ended a process the judge ran, and how a
//!   report names it.
//! - `ending`: what a judge a signal ends leaves behind, which is no
//!   directory of a run and no process of a tool.
//! - [`progress`]: what a long judgement shows as it goes, each run of TLC
//!   as it starts and how far its search has gone.
//! - [`discharge`]: the discharge cache of ADR 0169, D6: what a discharger
//!   concluded, kept under the digest of its inputs (ADR 0179, D5).
//! - `attestation` (the `cli` feature's): the integrator's namespace of that
//!   cache, each record an in-toto statement of one obligation's judgment
//!   signed by an executor, its revocation and its sampling (ADR 0169, D6).
//! - `judge` (the `cli` feature's): what a judgment decides of a
//!   candidate, every obligation discharged, the derivation monotone, the
//!   manifests agreeing and the grandfather list shrinking (ADR 0169, D7).
//! - `discharger` (the `cli` feature's): the run of an inductive obligation
//!   by the pinned Apalache and the judgment written of it, which an
//!   executor signs: `sce-codegen formal discharge` (ADR 0169, D6).
//! - [`obligations`]: the obligations the generator derives of a set of
//!   documents, each by its name, its statement, its dischargers, its inputs
//!   and its key: `sce-codegen formal obligations` (ADR 0169, D5).
//! - [`discharges`]: the hand-written manifests held to the obligations
//!   derived, both ways: `sce-codegen formal discharges` (ADR 0169, D5).
//! - [`derived`]: an obligation manifest read back, the base's a candidate's
//!   derivation is held to (ADR 0169, D7).
//! - [`grandfather`]: the obligations that failed where their kind's
//!   derivation was introduced, a list that only shrinks (ADR 0169, D9).
//! - [`costs`]: what a call of each algorithm and a macrostep of each
//!   statechart of a set of documents costs at most, its term and its value
//!   at the build's limits beside its budgets: `sce-codegen formal costs`
//!   (ADR 0169, D2 item 5).
//! - `allowlist` (a native build's): what a downstream repository may hold
//!   beside its documents, generated, a seam's body or exempted with its
//!   reason, judged at the revision of SCE it pins: `sce-codegen formal
//!   allowlist` (ADR 0169, D13 and D14).
//! - [`error`]: the `formal/*` diagnostics a judge leaves through
//!   (`SCE_ERROR_CONTRACT.md` §6).

mod algorithm_terms;
// The judges of a seam's implementations and of a downstream allowlist read
// what only a native build writes and holds: a seam's harnesses and its
// readers (`crate::forge::generator`'s seam modules) and the action cache
// (`crate::action`). Every other module compiles on every target, the
// model of a document among them, which the generators of every lane ask.
#[cfg(not(target_arch = "wasm32"))]
pub mod allowlist;
pub mod apalache;
#[cfg(feature = "cli")]
pub mod attestation;
pub mod behaviour;
pub mod cbmc;
pub mod costs;
pub mod coverage;
pub mod derived;
pub mod discharge;
#[cfg(feature = "cli")]
pub mod discharger;
pub mod discharges;
mod document_flat;
mod document_index;
pub mod document_jani;
pub mod document_model;
pub(crate) mod ending;
pub mod error;
pub mod event_run;
pub mod grandfather;
pub mod houdini;
pub mod imports;
pub mod inductive;
pub mod isolation;
pub mod iteration;
#[cfg(feature = "cli")]
pub mod judge;
pub mod kani;
mod lift_text;
pub mod models;
pub mod obligations;
pub mod observed;
pub mod outside;
pub mod paths;
pub mod progress;
pub mod proofs;
pub mod properties;
pub mod quantities;
#[cfg(feature = "cli")]
pub mod recompute;
pub mod replay;
pub mod requires;
pub mod run_store;
pub mod schedules;
pub mod seam_model;
#[cfg(not(target_arch = "wasm32"))]
pub mod seam_rule;
#[cfg(not(target_arch = "wasm32"))]
pub mod seam_rule_c11;
#[cfg(not(target_arch = "wasm32"))]
pub mod seam_verus;
#[cfg(not(target_arch = "wasm32"))]
pub mod seams;
pub mod self_composed;
pub mod shards;
pub mod signals;
pub mod snowcat;
mod static_terms;
pub mod storm;
pub mod symbolic;
mod text_forms;
pub mod theorems;
pub mod tla_lex;
pub mod tla_print;
pub mod tla_value;
pub mod tlaps;
pub mod tlaps_skeleton;
pub mod tlc;
pub mod toolchain;
pub mod tools;
pub mod traces;
pub mod units;
pub mod verdicts;
pub mod view_model;
pub mod witness;

pub use error::{FormalError, MemoryLimit};

/// A fresh directory under the system's temporary directory, removed when the
/// value is dropped: TLC writes its state files beside the module it reads, so
/// each run is given a directory of its own. A signal that ends the judge
/// removes it too, and one a judge left whose process is gone is removed by
/// the first of the next judge's (`ending`).
///
/// It is created exclusively (`create_dir`, which fails where the name is
/// taken), and a taken name is passed over for the next. Its name (the
/// process number, the moment and a count) is unique among the runs of one
/// host, but not between two containers whose processes may have one number
/// and share a temporary directory; created so, no two runs ever share one.
pub(crate) struct WorkDir {
    dir: ending::Dir,
}

impl WorkDir {
    pub(crate) fn new(purpose: &str) -> Result<Self, FormalError> {
        static SWEPT: std::sync::Once = std::sync::Once::new();
        let temporary = std::env::temp_dir();
        SWEPT.call_once(|| ending::sweep(&temporary));
        Self::new_in(&temporary, purpose)
    }

    /// A fresh directory under `parent`: a tool is unpacked beside the place it
    /// is installed in, so that moving it there is a rename on one file system
    /// and not a copy across two, which a rename cannot do.
    pub(crate) fn new_in(parent: &std::path::Path, purpose: &str) -> Result<Self, FormalError> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        /// The most names taken by another run passed over before giving up.
        const ATTEMPTS: u32 = 64;
        let failed = |path: &std::path::Path, e: std::io::Error| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!("cannot create {}: {e}", path.display()),
        };
        std::fs::create_dir_all(parent).map_err(|e| failed(parent, e))?;
        let mut passed_over = 0;
        loop {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos());
            let path = parent.join(format!(
                "{}{purpose}-{}-{nanos}-{}",
                ending::DIR_PREFIX,
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match ending::create_dir(&path) {
                Ok(dir) => return Ok(Self { dir }),
                Err(e)
                    if e.kind() == std::io::ErrorKind::AlreadyExists && passed_over < ATTEMPTS =>
                {
                    passed_over += 1;
                }
                Err(e) => return Err(failed(&path, e)),
            }
        }
    }

    pub(crate) fn path(&self) -> &std::path::Path {
        self.dir.path()
    }
}

/// What opens the line of a module `sce-codegen model` writes that names the
/// modules of the semantics it was written against: after it, their digest
/// ([`semantics_digest`]).
pub(crate) const SEMANTICS_MARK: &str = "\\* sce-semantics-sha256: ";

/// What the head of every module `sce-codegen model` writes says of who
/// wrote it, whichever it is (a document's model, its flat module, its
/// assumptions or its timed module), read with the head's lines joined: each
/// head is wrapped its own way.
const WRITTEN_BY_MODEL: &str = "`sce-codegen model";

/// What the same head says of how the module is changed.
const NEVER_EDITED: &str = "regenerate it, never edit it";

/// The digest of the modules of the semantics this judge carries
/// ([`document_model::SEMANTICS_MODULES`]): the lowercase hex SHA-256 of each
/// one's name and text, in their order, each ended by a zero byte, which no
/// module holds.
static SEMANTICS_DIGEST: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let mut bytes = Vec::new();
    for (module, text) in document_model::SEMANTICS_MODULES {
        bytes.extend_from_slice(module.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(0);
    }
    discharge::sha256_hex(&bytes)
});

/// The digest of the modules of the semantics this judge carries, which a
/// module `sce-codegen model` writes names in its head ([`semantics_mark`])
/// and the judge holds it to (docs/adr/0211, D6).
pub fn semantics_digest() -> &'static str {
    &SEMANTICS_DIGEST
}

/// The line of its head in which a module `sce-codegen model` writes names
/// the semantics it was written against: a comment, so no tool reads it.
pub(crate) fn semantics_mark() -> String {
    format!("{SEMANTICS_MARK}{}", semantics_digest())
}

/// What is wrong with the module `name`, whose text is `text`, as one
/// `sce-codegen model` wrote, or None (docs/adr/0211, D6): its head names
/// other modules of the semantics than this judge carries, or says that
/// `sce-codegen model` wrote it and names none. Such a module was written by
/// another revision of the generator than the one that judges it: the judge
/// stages its own semantics beside it, which the module may no longer fit,
/// and what SANY or TLC would then say of it names no cause. A module a
/// person wrote says neither and is held to nothing here.
pub(crate) fn written_against_problem(name: &str, text: &str) -> Option<String> {
    let head: Vec<&str> = text
        .lines()
        .skip_while(|line| !line.contains("MODULE"))
        .skip(1)
        .take_while(|line| line.starts_with("\\*"))
        .collect();
    let carried = semantics_digest();
    let short = |digest: &str| digest.get(..12).unwrap_or(digest).to_string();
    match head
        .iter()
        .find_map(|line| line.strip_prefix(SEMANTICS_MARK))
        .map(str::trim)
    {
        Some(named) if named == carried => None,
        Some(named) => Some(format!(
            "{name} was written by sce-codegen model against other semantics modules than \
             this judge carries (it names {}, and the judge's are {}): regenerate it at this \
             revision",
            short(named),
            short(carried)
        )),
        None => {
            let said = head
                .iter()
                .map(|line| line.trim_start_matches("\\*").trim())
                .collect::<Vec<_>>()
                .join(" ");
            (said.contains(WRITTEN_BY_MODEL) && said.contains(NEVER_EDITED)).then(|| {
                format!(
                    "{name} was written by sce-codegen model and does not name the semantics \
                     modules it was written against: regenerate it at this revision"
                )
            })
        }
    }
}

/// What is wrong with the modules of `sources` that `sce-codegen model`
/// wrote ([`written_against_problem`]), each as one line, in the order of
/// their names.
fn written_against_problems(sources: &std::path::Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(sources) else {
        return Vec::new();
    };
    let mut modules: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "tla"))
        .collect();
    modules.sort();
    modules
        .iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let text = std::fs::read_to_string(path).ok()?;
            written_against_problem(&name, &text)
        })
        .collect()
}

/// What is wrong with the modules of the semantics in `sources`
/// ([`document_model::SEMANTICS_MODULES`]), each as one line: a file there of
/// the name of one whose text is not the judge's, and a module there that
/// `sce-codegen model` wrote against other modules of the semantics than the
/// judge's ([`written_against_problem`]). The judge supplies its own copy of
/// each to every run, so a directory needs none; one it holds must be the
/// judge's, since a run reads the judge's and a reader of the directory would
/// read the other, and a module written over the semantics must have been
/// written over the judge's.
pub(crate) fn semantics_problems(sources: &std::path::Path) -> Vec<String> {
    // A copy is held to the text the checkers read: the prover's text of a
    // module of the semantics is the judge's to stage, never a directory's.
    let mut problems: Vec<String> = carried_modules(iteration::Reader::Checker)
        .into_iter()
        .filter_map(|(module, text)| {
            let name = format!("{module}.tla");
            match std::fs::read_to_string(sources.join(&name)) {
                Ok(found) if found == text => None,
                Ok(_) => Some(format!(
                    "{name} is not the semantics this judge carries; remove it, the judge \
                     supplies it"
                )),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => Some(format!("{name} cannot be read: {e}")),
            }
        })
        .collect();
    problems.extend(written_against_problems(sources));
    problems
}

/// The modules the judge carries and stages into every run, by name and
/// text: the semantics as `reader` reads it
/// ([`document_model::semantics_read_by`]), then the meaning of a view's plan
/// ([`view_model::MODULE`], docs/adr/0151, step 4 of its order), which a
/// module that reads it extends by name and which is no part of the
/// semantics' digest.
fn carried_modules(reader: iteration::Reader) -> Vec<(&'static str, &'static str)> {
    document_model::semantics_read_by(reader)
        .chain([view_model::MODULE])
        .collect()
}

/// Every file a run is staged with, by the name it is staged under, with its
/// bytes: every module of `sources` (each `.tla` there), then the judge's own
/// copy of each module of the semantics it carries as `reader` reads it
/// ([`carried_modules`]), then `extra` (name, text), each over a file of the
/// same name before it. It is the one account of what a run reads beside the
/// tool: [`stage_modules`] writes it, and the store of runs keys a run by it
/// (`run_store`), so no run reads what its key leaves out.
pub(crate) fn staged_files(
    sources: &std::path::Path,
    extra: &[(String, String)],
    reader: iteration::Reader,
) -> Result<std::collections::BTreeMap<std::ffi::OsString, Vec<u8>>, FormalError> {
    let read_failed = |e: std::io::Error| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!("cannot read the modules of {}: {e}", sources.display()),
    };
    let mut staged = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(sources).map_err(read_failed)? {
        let path = entry.map_err(read_failed)?.path();
        if path.extension().is_some_and(|ext| ext == "tla") {
            if let Some(name) = path.file_name() {
                let bytes = std::fs::read(&path).map_err(read_failed)?;
                staged.insert(name.to_os_string(), bytes);
            }
        }
    }
    // One module of the semantics, `Iteration`, has two texts of one
    // interface, and the reader of the run chooses which is staged: TLC and
    // Apalache read Apalache's own folds, which Apalache unrolls as built-ins
    // and refuses of a recursive operator, and tlapm reads each defined by a
    // function defined by recursion over the naturals, since it reads neither
    // Apalache.tla nor an operator declared RECURSIVE (docs/adr/0179, "Amended
    // 2026-12-06: the proof side reads core TLA+"). Every run is given those
    // definitions as a module of their own too, `IterationDefined`, which a
    // model of TLC holds to the folds the checkers read.
    for (module, text) in carried_modules(reader) {
        staged.insert(format!("{module}.tla").into(), text.as_bytes().to_vec());
    }
    for (name, text) in extra {
        staged.insert(name.into(), text.as_bytes().to_vec());
    }
    Ok(staged)
}

/// Write every file a run is staged with ([`staged_files`]) into `into`,
/// where a tool reads them: the modules of `sources`, the judge's own copy
/// of each module of the semantics it carries as `reader` reads it, and
/// `extra` (name, text) beside them. Every runner stages a run so: each reads
/// the modules of one directory, the semantics the judge carries and the
/// files the judge writes for that run. A module of the semantics in
/// `sources` that is not the judge's is refused ([`semantics_problems`]),
/// never staged over, and so is a module there written over other semantics
/// than the judge's.
pub(crate) fn stage_modules(
    sources: &std::path::Path,
    into: &std::path::Path,
    extra: &[(String, String)],
    reader: iteration::Reader,
) -> Result<(), FormalError> {
    let problems = semantics_problems(sources);
    if !problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: sources.display().to_string(),
            problems,
        });
    }
    let copy_failed = |e: std::io::Error| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!(
            "cannot copy the modules of {} into {}: {e}",
            sources.display(),
            into.display()
        ),
    };
    for (name, bytes) in staged_files(sources, extra, reader)? {
        std::fs::write(into.join(name), bytes).map_err(copy_failed)?;
    }
    Ok(())
}

/// The status the shell that bounds a process leaves with when it cannot set
/// the bound, before the tool runs.
const BOUND_REFUSED: i32 = 125;

/// What one process printed and how it ended: its status, or the signal
/// that ended it where one did.
pub(crate) struct Ran {
    pub(crate) status: Option<i32>,
    pub(crate) signal: Option<i32>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    /// Whether the guard on its wall clock ended it ([`run_guarded`]).
    pub(crate) guarded: bool,
    /// The most resident memory the tool's process was read to hold, in
    /// kilobytes, where it was read ([`ending::Ended::peak_kb`]).
    pub(crate) peak_kb: Option<u64>,
}

/// Run `program` with `args`, its data and that of every process it starts
/// bounded by `megabytes` (`ulimit -d`, which every process it starts
/// inherits): tlapm and its back ends are run so, and Kani with the compiler and
/// the checker it starts. `prepare` gives the run its directory and its
/// environment; `tool` names the program where it cannot run.
pub(crate) fn run_bounded(
    tool: &str,
    program: &std::path::Path,
    args: &[String],
    megabytes: u64,
    prepare: impl FnOnce(&mut std::process::Command),
) -> Result<Ran, FormalError> {
    run_guarded(tool, program, args, megabytes, None, prepare)
}

/// Run `program` as [`run_bounded`] does, and end it, with every process it
/// started, where it runs past `guard` ([`ending::output_within`]); the run
/// says whether the guard ended it.
pub(crate) fn run_guarded(
    tool: &str,
    program: &std::path::Path,
    args: &[String],
    megabytes: u64,
    guard: Option<std::time::Duration>,
    prepare: impl FnOnce(&mut std::process::Command),
) -> Result<Ran, FormalError> {
    let kilobytes = megabytes.saturating_mul(1024);
    let mut command = std::process::Command::new("/bin/sh");
    command
        .arg("-c")
        .arg("ulimit -d \"$1\" || exit 125; shift; exec \"$@\"")
        .arg("sce-formal")
        .arg(kilobytes.to_string())
        .arg(program)
        .args(args)
        .stdin(std::process::Stdio::null());
    prepare(&mut command);
    let ending::Ended {
        output,
        guarded,
        peak_kb,
    } = ending::output_watched(&mut command, &|_line: &str| {}, guard).map_err(|e| {
        FormalError::ToolUnavailable {
            tool: tool.to_string(),
            detail: format!("cannot run {}: {e}", program.display()),
        }
    })?;
    match output.status.code() {
        Some(BOUND_REFUSED) => Err(FormalError::ToolUnavailable {
            tool: "a bound on memory".to_string(),
            detail: format!("the shell refused ulimit -d {kilobytes}"),
        }),
        Some(126 | 127) => Err(FormalError::ToolUnavailable {
            tool: tool.to_string(),
            detail: format!(
                "{} could not be run: {}",
                program.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        }),
        status => Ok(Ran {
            status,
            // The bounding shell runs the tool by `exec`, so the signal
            // that ended the process is the tool's own.
            signal: signals::of(output.status),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            guarded,
            peak_kb,
        }),
    }
}

/// The root of the Git work tree that holds `manifest`, which the paths of a
/// manifest are read from; `read_as` names the manifest in the refusal of one
/// that is in no work tree.
pub(crate) fn work_tree_root(
    manifest: &std::path::Path,
    read_as: &str,
) -> Result<std::path::PathBuf, FormalError> {
    let dir = manifest
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let ran = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|e| FormalError::ToolUnavailable {
            tool: "git".to_string(),
            detail: format!(
                "cannot run git to find the work tree of {}: {e}",
                manifest.display()
            ),
        })?;
    if !ran.status.success() {
        return Err(FormalError::Declaration {
            manifest: manifest.display().to_string(),
            problems: vec![format!(
                "is in no Git work tree, and {read_as} is read from the root of the one that holds it: {}",
                String::from_utf8_lossy(&ran.stderr).trim()
            )],
        });
    }
    Ok(std::path::PathBuf::from(
        String::from_utf8_lossy(&ran.stdout).trim(),
    ))
}

/// Where the whole output of each run of `tool` is kept: `formal/<tool>` under
/// the build's target directory, the one `CARGO_TARGET_DIR` names, or the work
/// tree's `target` where it names none.
pub(crate) fn log_dir_of(
    root: &std::path::Path,
    target: Option<&std::ffi::OsStr>,
    tool: &str,
) -> std::path::PathBuf {
    target
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
        .join("formal")
        .join(tool)
}

/// Each `{NAME}` of `text` whose NAME is spelt as a Rust constant is (a
/// capital, then capitals, digits and underscores): the placeholder of a
/// format string that a part of a generated module pushed as a plain string
/// left unsubstituted, which TLC reads as the set of whatever NAME is, and
/// SANY refuses where NAME is defined nowhere. A set TLA+ writes (`{}`,
/// `{"a"}`, `{x}`, `{<<"go">>}`) is never one.
#[cfg(test)]
pub(crate) fn unsubstituted_placeholders(text: &str) -> Vec<&str> {
    let placeholder = regex::Regex::new(r"\{[A-Z][A-Z0-9_]*\}").expect("a valid expression");
    placeholder
        .find_iter(text)
        .map(|found| found.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::iteration::Reader;
    use super::*;

    /// Turns red if a placeholder left in a generated module is not found
    /// (the one `Taking` once held among them), or a set TLA+ writes is
    /// taken for one.
    #[test]
    fn a_placeholder_left_in_braces_is_found_and_a_set_is_not() {
        assert_eq!(
            unsubstituted_placeholders(
                "Taking == IF CanStart THEN {DOCUMENT_PREFIX}NoEvent ELSE taking\n\
                 Capacity == {QUEUE_CAPACITY2} \\cup {A}"
            ),
            ["{DOCUMENT_PREFIX}", "{QUEUE_CAPACITY2}", "{A}"]
        );
        for set in [
            "{}",
            "{\"a\"}",
            "{x}",
            "{<<\"tamper\">>}",
            "{NoEvent}",
            "{TRUE, FALSE}",
            "{ A }",
            "{_A}",
            "{1}",
            "[a |-> {}]",
        ] {
            assert!(unsubstituted_placeholders(set).is_empty(), "{set}");
        }
    }

    /// Turns red if a run whose sources hold no module of the semantics is
    /// staged without the judge's own copy of each, or without the meaning of
    /// a view's plan (docs/adr/0151, step 4 of its order), or loses the
    /// modules of its sources or the files written for it.
    #[test]
    fn a_run_is_staged_with_the_semantics_the_judge_carries() {
        let sources = WorkDir::new("test-stage-sources").expect("a working directory");
        let into = WorkDir::new("test-stage-into").expect("a working directory");
        std::fs::write(sources.path().join("M.tla"), "---- MODULE M ----\n====\n")
            .expect("written");
        let extra = [("M.cfg".to_string(), "INIT Init\n".to_string())];
        stage_modules(sources.path(), into.path(), &extra, Reader::Checker).expect("staged");
        for (module, text) in document_model::SEMANTICS_MODULES {
            let staged = std::fs::read_to_string(into.path().join(format!("{module}.tla")))
                .expect("the semantics is staged");
            assert_eq!(staged, text, "{module}");
        }
        let (view, text) = view_model::MODULE;
        let staged = std::fs::read_to_string(into.path().join(format!("{view}.tla")))
            .expect("the meaning of a view's plan is staged");
        assert_eq!(staged, text);
        assert!(into.path().join("M.tla").is_file());
        assert!(into.path().join("M.cfg").is_file());
    }

    /// The checkers and the prover are staged one module of the semantics,
    /// `Iteration`, in a text of their own, and every other module alike,
    /// with the definitions of the prover's folds as a module of their own.
    /// Turns red if the prover is given the text that reads Apalache, the
    /// checkers the text Apalache refuses, another module differs between
    /// them, or either is not given the definitions the prover reads.
    #[test]
    fn the_prover_is_staged_the_folds_in_core_tla() {
        let sources = WorkDir::new("test-stage-reader").expect("a working directory");
        let staged = |reader: Reader| {
            let into = WorkDir::new("test-stage-reader-into").expect("a working directory");
            stage_modules(sources.path(), into.path(), &[], reader).expect("staged");
            document_model::SEMANTICS_MODULES
                .iter()
                .map(|(module, _)| {
                    let path = into.path().join(format!("{module}.tla"));
                    let text = std::fs::read_to_string(path).expect("the semantics is staged");
                    (module.to_string(), text)
                })
                .collect::<std::collections::BTreeMap<String, String>>()
        };
        let checked = staged(Reader::Checker);
        let proved = staged(Reader::Prover);
        assert_eq!(checked[iteration::MODULE], iteration::CHECKED);
        assert_eq!(proved[iteration::MODULE], iteration::PROVED);
        for (module, text) in &checked {
            if module != iteration::MODULE {
                assert_eq!(&proved[module], text, "{module}");
            }
        }
        for reader in [Reader::Checker, Reader::Prover] {
            let into = WorkDir::new("test-stage-reader-defined").expect("a working directory");
            stage_modules(sources.path(), into.path(), &[], reader).expect("staged");
            let path = into
                .path()
                .join(format!("{}.tla", iteration::DEFINED_MODULE));
            let defined = std::fs::read_to_string(path).expect("the defined folds are staged");
            assert_eq!(defined, iteration::DEFINED, "{reader:?}");
        }
    }

    /// Turns red if two runs, made at once from many threads, are given one
    /// directory, or a directory is handed out that was not created, or one
    /// run's directory is removed with another's.
    #[test]
    fn runs_made_at_once_never_share_a_directory() {
        let made: Vec<WorkDir> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        (0..8)
                            .map(|_| WorkDir::new("test-at-once").expect("a working directory"))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            threads
                .into_iter()
                .flat_map(|thread| thread.join().expect("the thread ends"))
                .collect()
        });
        let paths: std::collections::BTreeSet<std::path::PathBuf> =
            made.iter().map(|dir| dir.path().to_path_buf()).collect();
        assert_eq!(paths.len(), 64, "two runs were given one directory");
        assert!(made.iter().all(|dir| dir.path().is_dir()));
        let mut dropped = Vec::new();
        let mut kept = Vec::new();
        for (at, dir) in made.into_iter().enumerate() {
            if at % 2 == 0 {
                dropped.push(dir);
            } else {
                kept.push(dir);
            }
        }
        let gone: Vec<std::path::PathBuf> =
            dropped.iter().map(|dir| dir.path().to_path_buf()).collect();
        drop(dropped);
        assert!(
            gone.iter().all(|path| !path.exists()),
            "a dropped run left its directory"
        );
        assert!(
            kept.iter().all(|dir| dir.path().is_dir()),
            "a run's directory went with another's"
        );
    }

    /// A module `sce-codegen model` wrote names the semantics it was written
    /// against, and the judge holds it to its own (docs/adr/0211, D6). Turns
    /// red if a module that names the judge's digest is refused, one that
    /// names another or says `sce-codegen model` wrote it and names none is
    /// let through, a module a person wrote is held to a digest, a line past
    /// the head is read as the head's, or a run is staged beside a stale
    /// module.
    #[test]
    fn a_generated_module_is_held_to_the_semantics_it_names() {
        let head = "---- MODULE M ----\n\\* The document m.scxml checked against AppendixD \
                    (docs/adr/0115,\n\\* D7), written by `sce-codegen model`: regenerate it, \
                    never edit it. The\n\\* module MFlat holds the tables.\n";
        let current = format!("{head}{}\nEXTENDS MFlat\n====\n", semantics_mark());
        assert_eq!(written_against_problem("M.tla", &current), None);
        let other = "0".repeat(64);
        let stale = format!("{head}{SEMANTICS_MARK}{other}\nEXTENDS MFlat\n====\n");
        let refused = format!(
            "M.tla was written by sce-codegen model against other semantics modules than this \
             judge carries (it names 000000000000, and the judge's are {}): regenerate it at \
             this revision",
            &semantics_digest()[..12]
        );
        assert_eq!(
            written_against_problem("M.tla", &stale).as_deref(),
            Some(refused.as_str())
        );
        let unmarked = format!("{head}EXTENDS MFlat\n====\n");
        assert_eq!(
            written_against_problem("M.tla", &unmarked).as_deref(),
            Some(
                "M.tla was written by sce-codegen model and does not name the semantics modules \
                 it was written against: regenerate it at this revision"
            )
        );
        let wrapped = "---- MODULE MAssumptions ----\n\\* gives them (docs/adr/0156, D4), \
                       written by `sce-codegen model\n\\* --assumptions`: regenerate it, never \
                       edit it. The flat module\nEXTENDS Naturals\n====\n";
        assert!(written_against_problem("MAssumptions.tla", wrapped).is_some());
        let by_hand = format!(
            "---- MODULE H ----\n\\* A model a person wrote.\nEXTENDS Naturals\n\\* \
             regenerate it, never edit it: `sce-codegen model\n{SEMANTICS_MARK}{other}\n====\n"
        );
        assert_eq!(written_against_problem("H.tla", &by_hand), None);
        let by_another = "---- MODULE P ----\n\\* written by `sce-codegen formal paths`: \
                          regenerate it, never edit it.\nEXTENDS M\n====\n";
        assert_eq!(written_against_problem("P.tla", by_another), None);

        let digest = semantics_digest();
        assert_eq!(digest.len(), 64);
        assert!(digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));

        let sources = WorkDir::new("test-stage-stale").expect("a working directory");
        let into = WorkDir::new("test-stage-stale-into").expect("a working directory");
        std::fs::write(sources.path().join("M.tla"), current.as_str()).expect("written");
        assert_eq!(semantics_problems(sources.path()), Vec::<String>::new());
        stage_modules(sources.path(), into.path(), &[], Reader::Checker)
            .expect("a current module is staged");
        std::fs::write(sources.path().join("M.tla"), stale.as_str()).expect("written");
        std::fs::write(sources.path().join("A.tla"), unmarked.as_str()).expect("written");
        let found = semantics_problems(sources.path());
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with("A.tla was written by sce-codegen model and does not"));
        assert_eq!(found[1], refused);
        match stage_modules(sources.path(), into.path(), &[], Reader::Checker) {
            Err(FormalError::Declaration { problems, .. }) => assert_eq!(problems, found),
            other => panic!("a stale module is refused, got {other:?}"),
        }
    }

    /// Turns red if a bounded run a signal ends is not told by the signal
    /// that ended it, or one that exits is given a signal.
    #[cfg(unix)]
    #[test]
    fn a_bounded_run_a_signal_ends_names_the_signal() {
        let shell = |script: &str| {
            run_bounded(
                "sh",
                std::path::Path::new("/bin/sh"),
                &["-c".to_string(), script.to_string()],
                1024,
                |_| {},
            )
            .expect("the shell runs")
        };
        let ended = shell("kill -9 $$");
        assert_eq!((ended.status, ended.signal), (None, Some(9)));
        let exited = shell("exit 3");
        assert_eq!((exited.status, exited.signal), (Some(3), None));
    }

    /// A directory may hold the semantics (this repository's `docs/formal`
    /// does) only as the judge carries it. Turns red if a copy that differs is
    /// staged over or let through, or an identical one is refused.
    #[test]
    fn a_copy_of_the_semantics_is_accepted_only_as_the_judges() {
        let sources = WorkDir::new("test-stage-copy").expect("a working directory");
        let into = WorkDir::new("test-stage-copy-into").expect("a working directory");
        for (module, text) in document_model::SEMANTICS_MODULES {
            std::fs::write(sources.path().join(format!("{module}.tla")), text).expect("written");
        }
        assert_eq!(semantics_problems(sources.path()), Vec::<String>::new());
        stage_modules(sources.path(), into.path(), &[], Reader::Checker)
            .expect("an identical copy is accepted");
        let (module, text) = document_model::SEMANTICS_MODULES[0];
        std::fs::write(
            sources.path().join(format!("{module}.tla")),
            format!("{text}\\* an edit\n"),
        )
        .expect("written");
        let expected = format!(
            "{module}.tla is not the semantics this judge carries; remove it, the judge supplies it"
        );
        assert_eq!(
            semantics_problems(sources.path()),
            std::slice::from_ref(&expected)
        );
        match stage_modules(sources.path(), into.path(), &[], Reader::Checker) {
            Err(FormalError::Declaration { problems, .. }) => assert_eq!(problems, [expected]),
            other => panic!("a copy that differs is refused, got {other:?}"),
        }
    }
}
