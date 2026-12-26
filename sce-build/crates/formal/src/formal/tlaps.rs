// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The one runner of TLAPS, and the judge of the theorems a models manifest
//! declares (docs/adr/0179, D4 and D5; docs/adr/0146, D4):
//! `sce-codegen formal theorems`.
//!
//! For each theorem the judge prints the skeleton of its proof
//! ([`super::tlaps_skeleton`]) and the skeleton of the run that takes a part
//! out of its invariant, a theorem that rests on a Houdini record as the
//! record gives it ([`super::theorems::resolve`]), and then, in this order:
//!
//! 1. refuses a module of either, generated or a person's, that takes a
//!    formula on trust (`formal/proof-unsound`): an `OMITTED`, an
//!    `AXIOM`, or an `ASSUME` outside the theorem's assumptions module;
//! 2. refuses a declaration not as the tree is (`formal/declaration`): the
//!    manifest judged whole as the judge of models judges it, and each
//!    theorem's names held to the definitions of the modules it reads
//!    ([`super::theorems::declared`]), with a recorded count of obligations
//!    where it does not owe the theorem;
//! 3. reads with SANY alone every module of the skeletons of each theorem the
//!    manifest owes, written and never proved whole, which no run proves
//!    unless `--only` names it ([`read_owed`]; docs/adr/0179, "Amended
//!    2026-12-14: a theorem written and never proved is owed");
//! 4. runs tlapm once for each module of the others, the skeleton's, each module of the
//!    person's the skeleton reads and each module of the semantics it reads
//!    that states a theorem (the equations of the folds of `Iteration`, as
//!    tlapm reads it), at most `--jobs` at once, each process and
//!    every back end it starts under the bound of data `--memory` sets, and
//!    reads the status of every obligation;
//!    with a line as each process starts and ends ([`started_line`],
//!    [`ended_line`]), which a person reads at once;
//! 5. refuses any obligation not proved, or a proof left missing or omitted
//!    (`formal/proof-incomplete`, naming the module, the theorem and the
//!    step), and then a count of proved obligations other than the recorded
//!    one, or a run without a part that leaves nothing unproved
//!    (`formal/verdict`).
//!
//! A module whose every obligation was proved is a discharge of the cache of
//! ADR 0169 D6 ([`super::discharge`]), keyed by its text, the text of every
//! module it reads, the pinned source of tlapm and the digest of every input
//! its build reads ([`super::toolchain::TlapsBuild::digest`]), the form its
//! output is read in, this reader's version and the options that change what
//! tlapm proves.
//! A module whose key is in the cache is not run again, and its record's
//! statuses are counted as a run's are. The memory a process is given and the
//! threads it runs are no part of the key: neither changes what tlapm proves,
//! only whether it finishes, and a run that did not finish is never kept.
//!
//! The output of tlapm is read by the one reader of the form the pin names
//! ([`read_output`], [`super::toolchain::TlapsOutput`]); no other code reads
//! it, so a release that prints another form is a new pin and a new reader,
//! and nothing else.
//!
//! No clock decides an obligation (docs/adr/0217). z3 is bounded by its
//! count of work (its `rlimit`), which a proof declares in tlapm's own
//! syntax, `SMTT("rN")` (`USE` for every obligation of a module, `BY` for
//! one step; a theorem's declared budget is printed as that `USE` in every
//! module of its skeleton, docs/adr/0221, D3, so it is a part of each
//! module's text and of its key), and which an obligation that declares none
//! is given by the judge ([`DEFAULT_RLIMIT`]) on the command line of tlapm's
//! solver ([`solver_command`]); the count z3 spent on each obligation is read
//! back and reported beside its bound. The default methods are the two whose every run ends by a bound of its own
//! ([`DEFAULT_METHODS`]); tlapm's own timeouts are stretched past the judge's
//! wall-clock guard ([`stretch`]), which ends a run that never ends. A run the
//! guard ended, and an obligation a clock ended, are undecided (tool), never a
//! failure of a proof.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::discharge::{self, Conclusion, Discharger, Key, KeyInputs, Record, Store};
use super::document_model::semantics_read_by;
use super::imports;
use super::iteration::Reader;
use super::models::{self, Model, Report};
use super::requires;
use super::theorems::{self, Library, Resolved, Theorem};
use super::tla_lex;
use super::tlaps_skeleton::{self, Definitions, Skeleton};
use super::tlc;
use super::toolchain::{self, TlapsOutput, TlapsPin};
use super::{run_guarded, signals, stage_modules, FormalError, MemoryLimit, Ran, WorkDir};

/// The version of this reading of tlapm's output, a part of every key: a
/// reader that reads the same output otherwise is another key.
pub const READER: &str = "2";

/// The resource units of z3 one unit of a budget `rN` stands for: tlapm's own
/// (`Method.rlimit_base` of the pinned source), so the judge's default reads
/// as the `SMTT("rN")` a proof declares.
pub const RLIMIT_UNIT: u64 = 3_000_000;

/// The most resource units z3 counts to: its `rlimit` is an unsigned 32-bit
/// integer, and 0 is no bound.
pub const RLIMIT_MAX: u64 = 0xFFFF_FFFF;

/// The bound of z3's work, in units of [`RLIMIT_UNIT`], on each obligation
/// whose proof declares none (`SMTT("rN")`) (docs/adr/0217, D2).
pub const DEFAULT_RLIMIT: u64 = 10;

/// The methods an obligation whose proof names none is given, in order
/// (tlapm's `--method`): the SMT solver, bounded by its `rlimit`, then Zenon,
/// bounded by its count of steps and the size of its heap. Isabelle, whose
/// tactics no count bounds, is tried only where a proof names it
/// (docs/adr/0217, D4).
pub const DEFAULT_METHODS: &str = "smt,zenon";

/// The options tlapm runs z3 with at the pin (`Params.z3`), which the
/// judge's solver command keeps ([`solver_command`]).
pub const Z3_OPTIONS: &str = "-smt2 -v:0 AUTO_CONFIG=false smt.MBQI=true";

/// The wall-clock guard on one run of tlapm where `--guard` names none, in
/// seconds: far past what a module's proof takes, so that it ends a run that
/// never ends and no other (docs/adr/0217, D3).
pub const DEFAULT_GUARD_SECONDS: u64 = 4 * 60 * 60;

/// The most seconds `--guard` may name: a week.
pub const MOST_GUARD_SECONDS: u64 = 7 * 24 * 60 * 60;

/// The shortest timeout, in seconds, a proof is taken to name
/// (`SMTT(0.01)`): tlapm's timeouts are stretched so that even it outlasts
/// the guard ([`stretch`]).
const SHORTEST_TIMEOUT_HUNDREDTHS: u64 = 1;

/// Why tlapm says a back end gave up where a clock ended it: its timeout of
/// the back end (`Timeout`, printed `timeout`) and its own timeout of the
/// obligation's processing before any back end (`internal timeout`), both
/// of the pinned source.
const CLOCK_REASONS: [&str; 2] = ["timeout", "internal timeout"];

/// The directory, inside a run's own, the solver command writes what z3 said
/// of each obligation into ([`solver_command`]).
const MEASURED_DIR: &str = "rlimit";

/// The fewest megabytes of data a tlapm process, and each back end it starts,
/// may be given: Isabelle's heap of TLA+ alone needs most of it.
pub const PROCESS_FLOOR_MB: u64 = 1024;

/// The megabytes `auto` sets aside for each process it runs at once.
pub const AUTO_MB_PER_JOB: u64 = 4096;

/// What a run of tlapm prints when it ran out of the memory it was given:
/// OCaml's runtime, as the exception it raises or as the abort of its
/// collector, the C library and the C++ one of a back end.
const OUT_OF_MEMORY: [&str; 5] = [
    "Out of memory",
    "Out_of_memory",
    "allocation failure during minor GC",
    "Cannot allocate memory",
    "std::bad_alloc",
];

/// The most lines a reading keeps of what tlapm printed last outside the
/// toolbox's messages, and the most characters it keeps of each.
const TAIL_LINES: usize = 8;
const TAIL_WIDTH: usize = 200;

/// The processes a judge runs at once, as `--jobs` gives them: tlapm's of
/// `formal theorems`, and Apalache's of a round of Houdini of `formal models`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jobs {
    /// As many as the processors and the memory allow ([`Budget::within`],
    /// [`super::houdini::Budget::within`]).
    Auto,
    Count(NonZeroUsize),
}

/// Read `--jobs`: a count of at least one, or `auto`.
pub fn jobs_spec(text: &str) -> Result<Jobs, String> {
    if text == "auto" {
        return Ok(Jobs::Auto);
    }
    text.parse::<NonZeroUsize>()
        .map(Jobs::Count)
        .map_err(|_| format!("jobs is a count of at least 1, or auto, got {text:?}"))
}

/// The data each tlapm process may use, as `--memory` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessMemory {
    /// What this process may use, divided among the processes run at once.
    Auto,
    Megabytes(u64),
}

/// Read `--memory`: megabytes of at least [`PROCESS_FLOOR_MB`], or `auto`.
pub fn memory_spec(text: &str) -> Result<ProcessMemory, String> {
    if text == "auto" {
        return Ok(ProcessMemory::Auto);
    }
    let megabytes = text
        .parse::<u64>()
        .map_err(|_| format!("memory is a count of megabytes, or auto, got {text:?}"))?;
    if megabytes < PROCESS_FLOOR_MB {
        return Err(format!(
            "memory is at least {PROCESS_FLOOR_MB} megabytes for each process, or auto, got \
             {megabytes}"
        ));
    }
    Ok(ProcessMemory::Megabytes(megabytes))
}

/// What the judge runs tlapm with: the processes at once, the threads each
/// runs its back ends on, and the megabytes of data each process and each of
/// its back ends may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub jobs: NonZeroUsize,
    pub threads: NonZeroUsize,
    pub megabytes: u64,
}

impl Budget {
    /// The budget of `jobs` and `memory` on this machine: every processor
    /// this process may run on, and the memory its cgroup or the machine
    /// allows it.
    pub fn of(jobs: Jobs, memory: ProcessMemory) -> Self {
        Self::within(
            jobs,
            memory,
            tlc::available_workers(),
            tlc::read_allowed_megabytes().unwrap_or(tlc::UNREAD_MEMORY_MB),
        )
    }

    /// The budget of `jobs` and `memory` within `workers` processors and
    /// `allowed_mb` megabytes: `auto` runs as many processes as there are
    /// processors and [`AUTO_MB_PER_JOB`] of memory for, at least one; the
    /// processors are divided among them as threads, at least one each; and
    /// `auto` memory divides what is allowed among them, never under
    /// [`PROCESS_FLOOR_MB`].
    pub fn within(
        jobs: Jobs,
        memory: ProcessMemory,
        workers: NonZeroUsize,
        allowed_mb: u64,
    ) -> Self {
        let jobs = match jobs {
            Jobs::Count(count) => count,
            Jobs::Auto => {
                let by_memory = usize::try_from(allowed_mb / AUTO_MB_PER_JOB).unwrap_or(usize::MAX);
                NonZeroUsize::new(workers.get().min(by_memory)).unwrap_or(NonZeroUsize::MIN)
            }
        };
        let threads = NonZeroUsize::new(workers.get() / jobs).unwrap_or(NonZeroUsize::MIN);
        let megabytes = match memory {
            ProcessMemory::Megabytes(megabytes) => megabytes,
            ProcessMemory::Auto => {
                (allowed_mb / u64::try_from(jobs.get()).unwrap_or(u64::MAX)).max(PROCESS_FLOOR_MB)
            }
        };
        Self {
            jobs,
            threads,
            megabytes,
        }
    }
}

/// How to judge a manifest's theorems.
pub struct Options<'a> {
    /// The digest of the sources of the generator the judge is part of, which
    /// a discharge it keeps names as its writer.
    pub generator: &'static str,
    /// One model's theorems, by the model's module, or one theorem, by its own.
    pub only: Option<&'a str>,
    pub budget: Budget,
    /// Write the counts of proved obligations into the manifest.
    pub record: bool,
    /// Write each skeleton into this directory and prove nothing.
    pub emit_skeleton: Option<&'a Path>,
    /// The wall clock a tlapm process may run on before the judge ends it.
    pub guard: Duration,
}

/// The wall-clock guard `--guard` names: a count of seconds from 1 to
/// [`MOST_GUARD_SECONDS`].
pub fn guard_spec(text: &str) -> Result<Duration, String> {
    text.parse::<u64>()
        .ok()
        .filter(|seconds| (1..=MOST_GUARD_SECONDS).contains(seconds))
        .map(Duration::from_secs)
        .ok_or_else(|| format!("{text:?} is no count of seconds from 1 to {MOST_GUARD_SECONDS}"))
}

/// The status of one obligation, as tlapm last reported it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Obligation {
    pub id: u64,
    /// The line the obligation starts on.
    pub line: usize,
    pub status: String,
    /// Why a back end gave up, where tlapm said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The bound of z3's work on it, in z3's resource units, where the
    /// judge's solver command ran z3 on it ([`solver_command`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rlimit: Option<u64>,
    /// The work z3 spent on it, its `:rlimit-count`, where z3 said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rlimit_count: Option<u64>,
    /// Each back end that failed it, in the order tlapm tried them: its name,
    /// why it gave up, and the time it was given and used. A reading's alone:
    /// how long a back end ran is the machine's, so a record keeps it not.
    #[serde(skip)]
    pub tried: Vec<String>,
}

impl Obligation {
    /// Whether it was proved: by a back end, or as trivial.
    pub fn proved(&self) -> bool {
        matches!(self.status.as_str(), "proved" | "trivial")
    }

    /// Whether a clock ended it unproved: a back end tlapm's timeout ended,
    /// or the processing tlapm's own watchdog ended before any back end. How
    /// long a step takes is the machine's, so it is undecided, never refuted
    /// (docs/adr/0217, D3).
    pub fn clock_ended(&self) -> bool {
        !self.proved()
            && self
                .reason
                .as_deref()
                .is_some_and(|why| CLOCK_REASONS.contains(&why))
    }

    /// Whether every back end it was given failed it, and no clock ended it:
    /// a failure the proof, and not the machine, decided.
    pub fn refuted(&self) -> bool {
        self.status == "failed" && !self.clock_ended()
    }

    /// Why it was not proved, as a line names it: each back end tlapm tried
    /// with why it gave up, or the reason tlapm gave where it named no back
    /// end that failed it.
    fn why(&self) -> Option<String> {
        if self.tried.is_empty() {
            self.reason.clone()
        } else {
            Some(self.tried.join("; "))
        }
    }

    /// What z3 spent on it against its bound, where z3 said both.
    fn work(&self) -> Option<String> {
        let (count, bound) = (self.rlimit_count?, self.rlimit?);
        Some(format!("z3's rlimit-count {count} of its rlimit {bound}"))
    }

    /// Whether tlapm finished with it: proved, or failed by every back end it
    /// was given to.
    fn finished(&self) -> bool {
        self.proved() || self.status == "failed"
    }
}

/// What tlapm printed of one module: the run that reports what the module's
/// proofs leave missing or omitted, and the run that proves, its standard
/// error and output, its exit status and the signal that ended it.
#[derive(Debug, Clone, Copy)]
pub struct Printed<'a> {
    pub summary: &'a str,
    pub messages: &'a str,
    pub status: Option<i32>,
    pub signal: Option<i32>,
}

/// What the judge read of one module's runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    /// The count of obligations tlapm reported, which it reports once it has
    /// read the module and generated them.
    pub count: Option<u64>,
    /// Every obligation tlapm listed, by its number, with its last status.
    pub obligations: BTreeMap<u64, Obligation>,
    /// The errors tlapm reported, and the lines that say it ended abnormally.
    pub errors: Vec<String>,
    /// The proofs the module leaves missing or omitted, as tlapm names them.
    pub gaps: Vec<String>,
    /// Whether the run that reports the module's proofs read it.
    pub summarized: bool,
    pub status: Option<i32>,
    /// The signal that ended the run that proves, where one did.
    pub signal: Option<i32>,
    /// Whether tlapm printed that it ran out of memory.
    pub out_of_memory: bool,
    /// The last lines the run that proves printed outside the toolbox's
    /// messages, at most `TAIL_LINES` of them, each clipped.
    pub tail: Vec<String>,
    /// The seconds of the guard that ended a run of the module, where one
    /// ended it: nothing of the module is decided.
    pub guarded: Option<u64>,
}

/// Where obligation `line` of `module`, whose text is `text`, is: the module,
/// the theorem and the step.
fn place(module: &str, text: &str, line: usize) -> String {
    let place = tla_lex::place_of(text, line);
    let mut at = module.to_string();
    if let Some(theorem) = &place.theorem {
        at = format!("{at}, theorem {theorem}");
    }
    if let Some(step) = &place.step {
        at = format!("{at}, step {}", step.trim_end_matches('.'));
    }
    at
}

impl Reading {
    /// The obligations proved.
    pub fn proved(&self) -> u64 {
        self.obligations.values().filter(|o| o.proved()).count() as u64
    }

    /// The obligations every back end failed.
    pub fn failed(&self) -> u64 {
        self.obligations
            .values()
            .filter(|o| o.status == "failed")
            .count() as u64
    }

    /// The obligations every back end failed and no clock ended
    /// ([`Obligation::refuted`]).
    pub fn refuted(&self) -> u64 {
        self.obligations.values().filter(|o| o.refuted()).count() as u64
    }

    /// What a clock left undecided of `module`, whose text is `text`, each as
    /// one line: the whole module where the guard ended its run, else each
    /// obligation a clock of tlapm's ended.
    pub fn undecided(&self, module: &str, text: &str) -> Vec<String> {
        if let Some(seconds) = self.guarded {
            return vec![format!(
                "{module}: the guard ended tlapm after {seconds} seconds, before it finished, so \
                 nothing of it is decided"
            )];
        }
        self.obligations
            .values()
            .filter(|o| o.clock_ended())
            .map(|o| {
                format!(
                    "{} (line {}): {} ({}): a clock ended it, so it is undecided",
                    place(module, text, o.line),
                    o.line,
                    o.status,
                    o.why().unwrap_or_default()
                )
            })
            .collect()
    }

    /// The proved obligation z3 came nearest its bound on, as the work it
    /// spent against its bound and the line: the margin by which the module
    /// is decided. An obligation z3 spent its whole bound on was proved by
    /// another back end, and is no margin of z3's.
    pub fn margin(&self) -> Option<String> {
        self.obligations
            .values()
            .filter(|o| o.proved())
            .filter_map(|o| Some((o.rlimit_count?, o.rlimit?, o.line)))
            .filter(|(count, bound, _)| count < bound)
            .max_by(|(a, x, _), (b, y, _)| {
                (u128::from(*a) * u128::from(*y)).cmp(&(u128::from(*b) * u128::from(*x)))
            })
            .map(|(count, bound, line)| {
                format!(
                    "z3's most work {count} of {bound} ({}%, line {line})",
                    u128::from(count) * 100 / u128::from(bound)
                )
            })
    }

    /// Whether tlapm reported the status of as many obligations as it
    /// counted: an obligation it counted and never reported is not finished.
    fn listed_whole(&self) -> bool {
        self.count == Some(self.obligations.len() as u64)
    }

    /// Whether tlapm read the module whole, reported no error, and finished
    /// every obligation it counted, each proved or failed: a reading whose
    /// failures are the module's.
    pub fn finished(&self) -> bool {
        self.errors.is_empty()
            && self.summarized
            && self.listed_whole()
            && self.obligations.values().all(Obligation::finished)
    }

    /// Whether the reading is finished, leaves no proof missing or omitted,
    /// and tlapm ended as a run that finished does: a reading of which a
    /// count means something.
    pub fn complete(&self) -> bool {
        self.finished() && self.gaps.is_empty() && self.status == Some(0)
    }

    /// What is not proved in `module`, whose text is `text`, each as one
    /// line naming the module, the theorem and the step. What a clock left
    /// undecided is no failure ([`Self::undecided`]): a run the guard ended
    /// has none, and an obligation a clock ended is not one.
    pub fn failures(&self, module: &str, text: &str) -> Vec<String> {
        if self.guarded.is_some() {
            return Vec::new();
        }
        let clocked = self.obligations.values().any(Obligation::clock_ended);
        let mut found: Vec<String> = self
            .errors
            .iter()
            .map(|error| format!("{module}: tlapm: {error}"))
            .collect();
        if self.errors.is_empty() {
            if !self.summarized {
                found.push(format!(
                    "{module}: tlapm reported none of its proofs, so it did not read the module"
                ));
            }
            match self.count {
                None => found.push(format!(
                    "{module}: tlapm reported no count of obligations, so it did not read the \
                     module whole"
                )),
                Some(count) if !self.listed_whole() => found.push(format!(
                    "{module}: tlapm counted {count} obligation(s) and reported the status of {}",
                    self.obligations.len()
                )),
                Some(_) => {}
            }
            // tlapm leaves with a status other than 0 where an obligation
            // failed; where a clock ended one, the status says nothing more.
            if self.status != Some(0) && !clocked {
                found.push(format!("{module}: tlapm ended {}", self.ending()));
            }
        }
        found.extend(self.gaps.iter().map(|gap| format!("{module}: {gap}")));
        for obligation in self
            .obligations
            .values()
            .filter(|o| !o.proved() && !o.clock_ended())
        {
            let reason = obligation
                .why()
                .map(|why| format!(" ({why})"))
                .unwrap_or_default();
            let work = obligation
                .work()
                .map(|work| format!("; {work}"))
                .unwrap_or_default();
            found.push(format!(
                "{} (line {}): {}{reason}{work}",
                place(module, text, obligation.line),
                obligation.line,
                obligation.status
            ));
        }
        found
    }

    /// How the run that proves ended when it did not end as one that
    /// finished does: its status, or the signal that ended it by number and
    /// name; whether it printed that it ran out of memory; and the last lines
    /// it printed outside the toolbox's messages. No such ending is left
    /// unexplained.
    fn ending(&self) -> String {
        let how = match (self.status, self.signal) {
            (Some(status), _) => format!("with status {status}"),
            (None, Some(signal)) => format!("on {}", signals::named(signal)),
            (None, None) => "on a signal it was not told".to_string(),
        };
        let memory = if self.out_of_memory {
            "it printed that it ran out of memory"
        } else {
            "it printed no word of running out of memory"
        };
        let tail = if self.tail.is_empty() {
            "it printed nothing outside the toolbox's messages".to_string()
        } else {
            format!(
                "the last lines it printed outside the toolbox's messages: {}",
                self.tail.join(" | ")
            )
        };
        format!("{how}; {memory}; {tail}")
    }
}

/// A line of what tlapm printed as a reading keeps it: at most
/// `TAIL_WIDTH` characters, and a mark where it was cut.
fn clipped(line: &str) -> String {
    match line.char_indices().nth(TAIL_WIDTH) {
        Some((at, _)) => format!("{}...", &line[..at]),
        None => line.to_string(),
    }
}

/// The two runs of tlapm a module is given ([`Runs`]), as a line of progress
/// names each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    /// The run that reads the module's proofs and counts its obligations.
    Summary,
    /// The run that proves.
    Proving,
}

impl Pass {
    fn name(self) -> &'static str {
        match self {
            Self::Summary => "the run that counts",
            Self::Proving => "the run that proves",
        }
    }
}

/// The line a judgement shows as tlapm starts `pass` of the module `label`,
/// the `place.0`th of the `place.1` modules it runs: a run of hours shows
/// what it is doing (docs/adr/0179, "Amended 2026-12-14: a theorem written and
/// never proved is owed").
pub fn started_line(label: &str, pass: Pass, (place, of): (usize, usize)) -> String {
    format!("start {label} ({place} of {of}): tlapm, {}", pass.name())
}

/// The line a judgement shows as tlapm ends `pass` of the module `label`,
/// `elapsed` after it started, the process as `ran` says it ended and
/// `reading` what the judge read of it: the obligations counted, and of the
/// run that proves those proved, those failed and those a clock ended; how
/// the process ended; whether it printed that it ran out of memory; and the
/// most resident memory it was read to hold. The time and the memory are the
/// machine's and decide nothing (docs/adr/0217): the line says how a run
/// went, and the verdict is read of the obligations alone.
pub(crate) fn ended_line(
    label: &str,
    pass: Pass,
    elapsed: Duration,
    ran: &Ran,
    reading: &Reading,
) -> String {
    let counted = reading.count.map_or_else(
        || "no count of obligations read".to_string(),
        |count| format!("{count} obligation(s)"),
    );
    let what = match pass {
        Pass::Summary => counted,
        Pass::Proving => {
            let clocked = reading
                .obligations
                .values()
                .filter(|o| o.clock_ended())
                .count();
            format!(
                "{counted}: {} proved, {} failed, {clocked} ended by a clock",
                reading.proved(),
                reading.refuted()
            )
        }
    };
    let how = if ran.guarded {
        "ended by the guard".to_string()
    } else {
        match (ran.status, ran.signal) {
            (Some(status), _) => format!("status {status}"),
            (None, Some(signal)) => format!("ended on {}", signals::named(signal)),
            (None, None) => "ended on a signal it was not told".to_string(),
        }
    };
    let memory = if reading.out_of_memory {
        "; it printed that it ran out of memory"
    } else {
        ""
    };
    let peak = ran.peak_kb.map_or_else(
        || "no peak resident memory read".to_string(),
        |kb| format!("peak resident {} MB", kb.div_ceil(1024)),
    );
    format!(
        "ended {label}: tlapm, {}, after {:.1} s: {what}; {how}{memory}; {peak}",
        pass.name(),
        elapsed.as_secs_f64()
    )
}

/// The arguments of the two runs of a module, without the threads the
/// proving run is given and the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Runs {
    /// The run that reports the proofs a module leaves missing or omitted.
    summary: &'static [&'static str],
    /// The run that proves, and reports each obligation's status.
    proving: &'static [&'static str],
}

/// The runs of a module, by the form their output is read in.
fn runs(form: TlapsOutput) -> Runs {
    match form {
        TlapsOutput::Toolbox => Runs {
            summary: &["--summary"],
            proving: &["--toolbox", "0", "0", "--nofp"],
        },
    }
}

/// Read what tlapm printed of one module, by the one reader of the form the
/// pin names.
pub fn read_output(form: TlapsOutput, printed: &Printed<'_>) -> Reading {
    match form {
        TlapsOutput::Toolbox => read_toolbox(printed),
    }
}

/// The lines outside a message of the toolbox that say tlapm ended without
/// finishing: an error it stopped on, or one it did not expect.
const ABNORMAL: [&str; 3] = [
    "Exiting because of the above error",
    "FATAL",
    "ending abnormally",
];

/// Read the toolbox's form: the summary's count and its missing and omitted
/// proofs, and the blocks `@!!BEGIN` .. `@!!END` of the proving run, each a
/// `type` and its fields, a field's value continued on the lines after it.
fn read_toolbox(printed: &Printed<'_>) -> Reading {
    let mut reading = Reading {
        status: printed.status,
        signal: printed.signal,
        ..Reading::default()
    };
    let mut summary_count: Option<u64> = None;
    for line in printed.summary.lines().map(str::trim) {
        if let Some(count) = line.strip_prefix("obligations_count") {
            reading.summarized = true;
            summary_count = count.trim_start_matches([' ', '=']).trim().parse().ok();
        } else if line.starts_with("missing_proof_") || line.starts_with("omitted_proof_") {
            reading.gaps.push(line.to_string());
        }
    }
    let mut block: Option<Vec<(String, String)>> = None;
    for line in printed.messages.lines() {
        if line == "@!!BEGIN" {
            block = Some(Vec::new());
            continue;
        }
        if line == "@!!END" {
            if let Some(fields) = block.take() {
                take_block(&mut reading, &fields);
            }
            continue;
        }
        match (&mut block, line.strip_prefix("@!!")) {
            (Some(fields), Some(field)) => {
                let (name, value) = field.split_once(':').unwrap_or((field, ""));
                fields.push((name.to_string(), value.to_string()));
            }
            (Some(fields), None) => {
                if let Some((_, value)) = fields.last_mut() {
                    value.push('\n');
                    value.push_str(line);
                }
            }
            (None, field) => {
                if ABNORMAL.iter().any(|marker| line.contains(marker)) {
                    reading.errors.push(line.trim().to_string());
                }
                let said = line.trim();
                if field.is_none() && !said.is_empty() {
                    reading.tail.push(clipped(said));
                    if reading.tail.len() > TAIL_LINES {
                        reading.tail.remove(0);
                    }
                }
            }
        }
    }
    if reading.count.is_none() {
        reading.count = summary_count;
    }
    reading.out_of_memory = OUT_OF_MEMORY
        .iter()
        .any(|marker| printed.messages.contains(marker) || printed.summary.contains(marker));
    reading
}

/// Take one message of the toolbox into `reading`: the count, an
/// obligation's status, or an error; a warning and any other type are read
/// past.
fn take_block(reading: &mut Reading, fields: &[(String, String)]) {
    let field = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, value)| value.trim())
    };
    match field("type") {
        Some("obligationsnumber") => {
            reading.count = field("count").and_then(|count| count.parse().ok());
        }
        Some("obligation") => {
            let Some(id) = field("id").and_then(|id| id.parse::<u64>().ok()) else {
                return;
            };
            let line = field("loc")
                .and_then(|loc| loc.split(':').next())
                .and_then(|line| line.trim().parse().ok())
                .unwrap_or(0);
            let reason = field("reason")
                .filter(|why| !why.is_empty())
                .map(str::to_string);
            let status = field("status").unwrap_or_default().to_string();
            let mut tried = reading
                .obligations
                .get(&id)
                .map(|known| known.tried.clone())
                .unwrap_or_default();
            if status == "failed" {
                let prover = field("prover").unwrap_or("a back end");
                let why = reason.as_deref().unwrap_or("failed");
                tried.push(match field("meth").filter(|meth| !meth.is_empty()) {
                    Some(meth) => format!("{prover}: {why} [{meth}]"),
                    None => format!("{prover}: {why}"),
                });
            }
            reading.obligations.insert(
                id,
                Obligation {
                    id,
                    line,
                    status,
                    reason,
                    rlimit: None,
                    rlimit_count: None,
                    tried,
                },
            );
        }
        Some("error") => reading.errors.push(
            field("msg")
                .filter(|msg| !msg.is_empty())
                .unwrap_or("an error with no message")
                .to_string(),
        ),
        _ => {}
    }
}

/// What a discharge record of TLAPS keeps as its result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Discharged {
    obligations: Vec<Obligation>,
}

/// The z3 tlapm's build carries, beside the program `tool` (`bin/tlaps` of
/// the place it is installed in): `lib/tlapm/backends/bin/z3`, where tlapm
/// finds its back ends at the pin. A solver command tlapm is given is run
/// with no search path of tlapm's, so it names z3 by this path.
fn bundled_z3(tool: &Path) -> Result<PathBuf, FormalError> {
    let z3 = tool
        .parent()
        .and_then(Path::parent)
        .map(|place| place.join("lib/tlapm/backends/bin/z3"))
        .filter(|z3| z3.is_file());
    z3.ok_or_else(|| FormalError::ToolUnavailable {
        tool: "TLAPS".to_string(),
        detail: format!(
            "no z3 beside {} in lib/tlapm/backends/bin: sce-codegen formal install",
            tool.display()
        ),
    })
}

/// `text` quoted for `/bin/sh`, as one word whatever it holds.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The command tlapm runs as its SMT solver (its `--solver`), which
/// `/bin/sh` runs with `$file` naming the obligation's file, and tlapm
/// sends its standard output to the file it reads the answer of. z3, at
/// `z3`, is run with the options tlapm runs it with ([`Z3_OPTIONS`]), bounded
/// by `units` of [`RLIMIT_UNIT`] unless the obligation names its own bound
/// (tlapm writes `(set-option :rlimit N)` into the file for `SMTT("rN")`, and
/// that bound is then the one z3 is given), and asked for its statistics
/// (`-st`). The bound and what z3 said are written into `measured`, in a
/// file named by the obligation's number (`;; Proof obligation #N`, which
/// tlapm writes as the toolbox numbers it), and what z3 said is given to
/// tlapm; z3's status is the command's.
fn solver_command(z3: &Path, units: u64, measured: &Path) -> String {
    let bound = units.saturating_mul(RLIMIT_UNIT).clamp(1, RLIMIT_MAX);
    let z3 = quoted(&z3.to_string_lossy());
    let measured = quoted(&measured.to_string_lossy());
    format!(
        "{{ n=$(sed -n 's/^;; Proof obligation #\\([0-9][0-9]*\\)$/\\1/p' \"$file\" | head -n 1); \
         [ -n \"$n\" ] || n=unnumbered; \
         b=$(sed -n 's/^(set-option :rlimit \\([0-9][0-9]*\\))$/\\1/p' \"$file\" | tail -n 1); \
         [ -n \"$b\" ] || b={bound}; \
         {z3} {Z3_OPTIONS} rlimit=\"$b\" -st \"$file\" >\"$file.z3\"; s=$?; \
         {{ echo \"rlimit $b\"; cat \"$file.z3\"; }} >>{measured}/\"$n\"; \
         cat \"$file.z3\"; rm -f \"$file.z3\"; (exit $s); }}"
    )
}

/// The factor tlapm stretches each of its timeouts by (`--stretch`): so far
/// that the shortest timeout a proof may name outlasts `guard`, so no clock
/// of tlapm's ends a back end before the guard ends the run.
fn stretch(guard: Duration) -> String {
    guard
        .as_secs()
        .max(1)
        .saturating_mul(100 / SHORTEST_TIMEOUT_HUNDREDTHS)
        .to_string()
}

/// The bound of z3's work and the work it spent, as the solver command wrote
/// them of one obligation ([`solver_command`]): the last bound written, and
/// the `:rlimit-count` of z3's statistics after it.
fn read_measured(text: &str) -> (Option<u64>, Option<u64>) {
    let (mut bound, mut count) = (None, None);
    for line in text.lines() {
        if let Some(written) = line.trim().strip_prefix("rlimit ") {
            bound = written.trim().parse().ok();
            count = None;
            continue;
        }
        let words: Vec<&str> = line
            .split_whitespace()
            .map(|word| word.trim_matches(['(', ')']))
            .collect();
        if let Some(at) = words.iter().position(|word| *word == ":rlimit-count") {
            count = words.get(at + 1).and_then(|n| n.parse().ok());
        }
    }
    (bound, count)
}

/// Give each obligation of `reading` the bound and the work the solver
/// command wrote of it into `measured`, where it ran z3 on it.
fn measure(reading: &mut Reading, measured: &Path) {
    for obligation in reading.obligations.values_mut() {
        let Ok(text) = std::fs::read_to_string(measured.join(obligation.id.to_string())) else {
            continue;
        };
        (obligation.rlimit, obligation.rlimit_count) = read_measured(&text);
    }
}

/// A reading of a module whose every obligation was proved, kept as a record.
fn reading_of(record: &Record) -> Option<Reading> {
    let discharged: Discharged = serde_json::from_value(record.result.clone()).ok()?;
    if !discharged.obligations.iter().all(Obligation::proved) {
        return None;
    }
    Some(Reading {
        count: Some(discharged.obligations.len() as u64),
        obligations: discharged
            .obligations
            .into_iter()
            .map(|o| (o.id, o))
            .collect(),
        summarized: true,
        status: Some(0),
        ..Reading::default()
    })
}

/// One module to prove: its name, its text, the modules a run of it is
/// given beside those of the manifest's directory, and its key.
struct Job {
    module: String,
    /// The module as a report names it.
    label: String,
    /// Whether it is of the run of a whole theorem, and not of the run
    /// without a part, whose obligations some must fail.
    whole: bool,
    text: String,
    extra: Vec<(String, String)>,
    key: Key,
}

/// A run of tlapm, its pin and where it is, the z3 its solver command runs,
/// and the guard on each process's wall clock.
struct Prover<'a> {
    tool: &'a Path,
    z3: &'a Path,
    pin: &'a TlapsPin,
    formal: &'a Path,
    budget: Budget,
    guard: Duration,
}

/// A module's reading, with the whole of what tlapm printed of it, or why
/// it could not be run.
type Proved = Result<(Reading, String), FormalError>;

impl Prover<'_> {
    /// Run the tool with `args` in `dir`, its data, and that of every
    /// process it starts, bounded by the budget's megabytes, and its wall
    /// clock by the guard ([`run_guarded`]).
    fn bounded(&self, dir: &Path, args: &[String]) -> Result<Ran, FormalError> {
        run_guarded(
            "TLAPS",
            self.tool,
            args,
            self.budget.megabytes,
            Some(self.guard),
            |command| {
                command.current_dir(dir);
            },
        )
    }

    /// Run tlapm on one module, in a directory of its own staged with the
    /// manifest's modules and the job's, and read what it printed; with the
    /// whole of it, which a record digests. `tell` is given a line as each
    /// of its two runs starts and as it ends ([`started_line`],
    /// [`ended_line`]), the module the `place`th of the modules run.
    fn prove(&self, job: &Job, place: (usize, usize), tell: &dyn Fn(String)) -> Proved {
        let dir = WorkDir::new("tlaps")?;
        stage_modules(self.formal, dir.path(), &job.extra, Reader::Prover)?;
        let file = format!("{}.tla", job.module);
        let runs = runs(self.pin.output);
        let mut asked: Vec<String> = runs.summary.iter().map(|a| a.to_string()).collect();
        asked.push(file.clone());
        tell(started_line(&job.label, Pass::Summary, place));
        let began = Instant::now();
        let summarized = self.bounded(dir.path(), &asked)?;
        let summary_text = format!("{}\n{}", summarized.stdout, summarized.stderr);
        let counted = read_output(
            self.pin.output,
            &Printed {
                summary: &summary_text,
                messages: "",
                status: summarized.status,
                signal: summarized.signal,
            },
        );
        tell(ended_line(
            &job.label,
            Pass::Summary,
            began.elapsed(),
            &summarized,
            &counted,
        ));
        let measured = dir.path().join(MEASURED_DIR);
        std::fs::create_dir(&measured).map_err(|e| FormalError::ToolUnavailable {
            tool: "TLAPS".to_string(),
            detail: format!("cannot make {}: {e}", measured.display()),
        })?;
        let mut asked: Vec<String> = runs.proving.iter().map(|a| a.to_string()).collect();
        asked.extend([
            "--method".to_string(),
            DEFAULT_METHODS.to_string(),
            "--stretch".to_string(),
            stretch(self.guard),
            "--solver".to_string(),
            solver_command(self.z3, DEFAULT_RLIMIT, &measured),
            "--threads".to_string(),
            self.budget.threads.to_string(),
            file,
        ]);
        tell(started_line(&job.label, Pass::Proving, place));
        let began = Instant::now();
        let proved = self.bounded(dir.path(), &asked)?;
        let messages = format!("{}\n{}", proved.stderr, proved.stdout);
        let mut reading = read_output(
            self.pin.output,
            &Printed {
                summary: &summary_text,
                messages: &messages,
                status: proved.status,
                signal: proved.signal,
            },
        );
        measure(&mut reading, &measured);
        if summarized.guarded || proved.guarded {
            reading.guarded = Some(self.guard.as_secs());
        }
        tell(ended_line(
            &job.label,
            Pass::Proving,
            began.elapsed(),
            &proved,
            &reading,
        ));
        if reading.out_of_memory {
            return Err(FormalError::OutOfMemory {
                tool: "tlapm".to_string(),
                limit: MemoryLimit::Process {
                    megabytes: self.budget.megabytes,
                },
            });
        }
        Ok((reading, format!("{summary_text}\n{messages}")))
    }
}

/// The key of `module` as `library` holds it and every module it reads:
/// the tool, `built` (the digest of every input its build read), the form its
/// output is read in, this reader, the options of the proving run, the
/// methods, z3's options and the bound of its work on an obligation whose
/// proof declares none, the module's text and the text of each module it
/// reads, by name. The guard is not: it decides nothing a record keeps.
fn key_of(
    pin: &TlapsPin,
    built: &str,
    library: &Library,
    module: &str,
    apalache: Option<&str>,
) -> Key {
    let runs = runs(pin.output);
    let mut inputs = KeyInputs::of(Discharger::Tlaps)
        .field("tool.version", pin.version.as_bytes())
        .field("tool.sha256", pin.sha256.as_bytes())
        .field("tool.build", built.as_bytes())
        .field("tool.output", pin.output.name().as_bytes())
        .field("reader", READER.as_bytes())
        .field("summary", runs.summary.join(" ").as_bytes())
        .field("proving", runs.proving.join(" ").as_bytes())
        .field("methods", DEFAULT_METHODS.as_bytes())
        .field("solver", format!("{Z3_OPTIONS} -st").as_bytes())
        .field("rlimit", DEFAULT_RLIMIT.to_string().as_bytes())
        .field("module", module.as_bytes());
    let mut read: Vec<String> = tla_lex::closure(module, &library.read);
    read.sort();
    for name in read {
        let text = library.texts.get(&name).map_or("", String::as_str);
        inputs = inputs.field(&format!("text {name}"), text.as_bytes());
    }
    if let Some(digest) = apalache {
        inputs = inputs.field("apalache", digest.as_bytes());
    }
    inputs.key()
}

/// Whether `module` is a module of the semantics, as tlapm reads it, that
/// states a theorem: the text of `Iteration` tlapm reads proves the equations
/// Apalache's definitions state of its folds, which every theorem that reads it
/// rests on, so a run of a theorem proves them with it.
fn proves_semantics(library: &Library, module: &str) -> bool {
    semantics_read_by(Reader::Prover).any(|(name, _)| name == module)
        && library
            .read
            .get(module)
            .is_some_and(|read| !read.facts.is_empty())
}

/// Whether a module `module` reads extends or instantiates a standard module
/// of Apalache's (`toolchain::APALACHE_LIBRARY`) the manifest's directory
/// does not hold: a run of it is given the pinned Apalache's standard modules,
/// as TLC's is. The value modules of the semantics extend `Variants`, which
/// tlapm reads; a theorem that reads `Apalache` is refused before
/// (`theorems::declared`).
fn reads_apalache(library: &Library, module: &str) -> bool {
    tla_lex::closure(module, &library.read).iter().any(|name| {
        library.read.get(name).is_some_and(|read| {
            read.extends.iter().chain(&read.instances).any(|named| {
                toolchain::APALACHE_LIBRARY.contains(&named.as_str())
                    && !library.read.contains_key(named)
            })
        })
    })
}

/// One theorem judged: its declaration, its skeletons, and the jobs of each
/// run.
struct Judged<'a> {
    theorem: &'a Theorem,
    /// Whether it is owed and `--only` does not name it: its skeletons are
    /// read by SANY and not proved ([`read_owed`]).
    read_only: bool,
    whole: Skeleton,
    without: Skeleton,
    whole_jobs: Vec<usize>,
    without_jobs: Vec<usize>,
}

/// The library of `library` and the modules of `skeleton`.
fn with_skeleton(library: &Library, skeleton: &Skeleton) -> Library {
    let mut with = library.clone();
    for (name, text) in &skeleton.modules {
        with.add(name, text);
    }
    with
}

/// Every theorem of `manifest` `only` asks for, with its model.
fn chosen<'a>(manifest: &'a models::Manifest, only: Option<&str>) -> Vec<(&'a Model, &'a Theorem)> {
    manifest
        .models
        .iter()
        .flat_map(|model| model.theorems.iter().map(move |theorem| (model, theorem)))
        .filter(|(model, theorem)| {
            only.is_none_or(|only| only == model.module || only == theorem.module)
        })
        .collect()
}

/// Prove every theorem `manifest_path` declares, with the modules beside
/// it, as it declares them. Each module's line goes to `report.out` once every
/// run has ended; how the lines leave the process is the caller's
/// ([`super::models::reported`]).
pub fn check(
    manifest_path: &Path,
    options: &Options<'_>,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let shown = manifest_path.display().to_string();
    let declaration = |problems: Vec<String>| FormalError::Declaration {
        manifest: shown.clone(),
        problems,
    };
    let text = std::fs::read_to_string(manifest_path)
        .map_err(|e| declaration(vec![format!("cannot be read: {e}")]))?;
    let manifest = models::parse(&text).map_err(|problem| declaration(vec![problem]))?;
    let formal = manifest_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // docs/adr/0220: the modules the manifest imports are read as the judge
    // of models reads them, and the digest it records of them is the one it
    // measured its counts over; that judge records it (`formal models
    // --record`), so a change is refused here whatever is asked.
    let imported = imports::resolve(manifest_path, &manifest, report)?;
    imported.unchanged(&shown, report)?;
    let imported_files = imported.files();
    // A module imported is held with its text, so a proof that reads it is
    // keyed by it, and is not beside the manifest, so no proof of its own is
    // asked of it here: its manifest's judgement proves its theorems.
    let library = Library::importing(formal, &imported_files);
    let asked = chosen(&manifest, options.only);
    if asked.is_empty() {
        if let Some(only) = options.only {
            return Err(declaration(vec![format!(
                "--only {only} names no model with a theorem and no theorem"
            )]));
        }
        (report.out)("the manifest declares no theorem");
        return Ok(());
    }
    // Each theorem as it is proved: one that rests on a Houdini record is of
    // the module the record's candidates are of, its invariant the subset the
    // record holds. One whose record is not there is no theorem to print, and
    // a problem of its declaration.
    let mut unresolved: Vec<String> = Vec::new();
    let resolved: Vec<Resolved> = asked
        .iter()
        .filter_map(
            |&(model, theorem)| match theorems::resolve(model, theorem, formal) {
                Ok(resolved) => Some(resolved),
                Err(problem) => {
                    unresolved.push(format!("{}: {problem}", theorem.module));
                    None
                }
            },
        )
        .collect();
    let mut judged: Vec<Judged<'_>> = resolved
        .iter()
        .map(|resolved| {
            let (of, theorem) = (resolved.of.as_str(), &resolved.theorem);
            let variables = library.variables_of(of);
            let definitions = Definitions::of(&library, of);
            Judged {
                theorem,
                read_only: theorem.is_owed() && options.only.is_none(),
                whole: tlaps_skeleton::print(of, theorem, &variables, &definitions),
                without: tlaps_skeleton::print_without(of, theorem, &variables, &definitions),
                whole_jobs: Vec::new(),
                without_jobs: Vec::new(),
            }
        })
        .collect();

    // D4, before tlapm runs: what a module of a theorem takes on trust.
    let mut findings: Vec<String> = Vec::new();
    for judging in &judged {
        for skeleton in [&judging.whole, &judging.without] {
            let with = with_skeleton(&library, skeleton);
            for finding in theorems::taken_on_trust(judging.theorem, &with) {
                if !findings.contains(&finding) {
                    findings.push(finding);
                }
            }
        }
    }
    if !findings.is_empty() {
        for finding in &findings {
            (report.out)(&format!("FAIL {finding}"));
        }
        return Err(FormalError::ProofUnsound {
            manifest: shown.clone(),
            findings,
        });
    }

    // The declaration, the whole manifest's, and the counts it records.
    let mut problems = models::declared(&manifest, formal, &imported, models::Records::Read);
    for problem in unresolved {
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    if !options.record && options.emit_skeleton.is_none() {
        for judging in &judged {
            if !judging.theorem.is_owed() && judging.theorem.recorded_obligations().is_none() {
                problems.push(format!(
                    "{}: records no count of obligations: run formal theorems --record and \
                     read the diff",
                    judging.theorem.module
                ));
            }
        }
    }
    if !problems.is_empty() {
        for problem in &problems {
            (report.out)(&format!("FAIL {problem}"));
        }
        return Err(declaration(problems));
    }

    if let Some(dir) = options.emit_skeleton {
        return emit(dir, (formal, &imported_files), &judged, report);
    }

    let pins = toolchain::pinned();
    let tool = toolchain::admitted_tlaps(&pins.tlaps)?;
    let z3 = bundled_z3(&tool)?;
    let built = pins.tlaps_build().digest();
    let store = match Store::local() {
        Ok(store) => Some(store),
        Err(err) => {
            (report.detail)(&format!("the discharge cache is not used: {err}"));
            None
        }
    };

    // docs/adr/0179, "Amended 2026-12-14": an owed theorem is no proof the
    // judgement makes, and its skeletons are read whole by SANY before any
    // tlapm runs, so a printer that writes what no reader reads is seen at
    // once.
    let owed: Vec<&Judged<'_>> = judged.iter().filter(|judging| judging.read_only).collect();
    if !owed.is_empty() {
        let read = read_owed(
            &owed,
            (formal, &imported_files),
            &library,
            &pins,
            options.budget,
            report,
        )?;
        if let Some(failure) = read.failure(&shown) {
            return Err(failure);
        }
    }
    let owed = owed.len();

    // The jobs: one per module, each module of the same key once.
    let mut jobs: Vec<Job> = Vec::new();
    let mut by_key: BTreeMap<Key, usize> = BTreeMap::new();
    let mut apalache: Option<Vec<(String, String)>> = None;
    for judging in &mut judged {
        if judging.read_only {
            continue;
        }
        let theorem = judging.theorem;
        for (skeleton, whole) in [(&judging.whole, true), (&judging.without, false)] {
            let with = with_skeleton(&library, skeleton);
            let mut modules: Vec<String> = theorem.generated_modules();
            if whole {
                modules.extend(
                    tla_lex::closure(&theorem.module, &with.read)
                        .into_iter()
                        .filter(|name| {
                            library.beside.contains(name) || proves_semantics(&library, name)
                        }),
                );
            }
            let label = |module: &str| {
                if whole {
                    module.to_string()
                } else {
                    format!("{module} (without {})", theorem.without)
                }
            };
            let mut indices = Vec::new();
            for module in modules {
                let needs_apalache = reads_apalache(&with, &module);
                let mut extra = skeleton.files();
                if needs_apalache {
                    if apalache.is_none() {
                        apalache = Some(apalache_modules(&pins.apalache)?);
                    }
                    extra.extend(apalache.iter().flatten().cloned());
                }
                extra.extend(imported_files.iter().cloned());
                let key = key_of(
                    &pins.tlaps,
                    &built,
                    &with,
                    &module,
                    needs_apalache.then_some(pins.apalache.sha256.as_str()),
                );
                let at = *by_key.entry(key.clone()).or_insert_with(|| {
                    jobs.push(Job {
                        label: label(&module),
                        whole,
                        text: with.texts.get(&module).cloned().unwrap_or_default(),
                        module,
                        extra,
                        key,
                    });
                    jobs.len() - 1
                });
                indices.push(at);
            }
            if whole {
                judging.whole_jobs = indices;
            } else {
                judging.without_jobs = indices;
            }
        }
    }

    let budget = options.budget;
    if !jobs.is_empty() {
        (report.out)(&format!(
            "tlapm {} ({} output): {} at once, {} thread(s) and {} megabytes of data each",
            pins.tlaps.version,
            pins.tlaps.output.name(),
            budget.jobs,
            budget.threads,
            budget.megabytes
        ));
        (report.out)(&format!(
            "methods {DEFAULT_METHODS}, z3 bounded by its rlimit, a guard of {} seconds on each \
             run",
            options.guard.as_secs()
        ));
    }
    let mut readings: Vec<Option<(Reading, bool)>> = jobs
        .iter()
        .map(|job| {
            store
                .as_ref()
                .and_then(|store| store.get(&job.key, Discharger::Tlaps))
                .and_then(|record| reading_of(&record))
                .map(|reading| (reading, true))
        })
        .collect();
    let misses: Vec<usize> = (0..jobs.len())
        .filter(|at| readings[*at].is_none())
        .collect();
    let prover = Prover {
        tool: &tool,
        z3: &z3,
        pin: &pins.tlaps,
        formal,
        budget,
        guard: options.guard,
    };
    if !misses.is_empty() {
        (report.detail)(&format!(
            "{} module(s) to run, {} read from the discharge cache",
            misses.len(),
            jobs.len() - misses.len()
        ));
    }
    let next = AtomicUsize::new(0);
    let finished: Mutex<BTreeMap<usize, Proved>> = Mutex::new(BTreeMap::new());
    // Each run's lines of progress go to `report.detail` as they are told,
    // which a person reads at once (`super::models::reported`): the lines
    // the verdict is read of wait for every run to end.
    let (tell, told) = std::sync::mpsc::channel::<String>();
    std::thread::scope(|scope| {
        for _ in 0..budget.jobs.get().min(misses.len()) {
            let tell = tell.clone();
            let (misses, next, prover, jobs, finished) =
                (&misses, &next, &prover, &jobs, &finished);
            crate::stack::spawn_scoped(scope, move || {
                let say = |line: String| {
                    // The receiver outlives every run, so a line is never
                    // sent to no one.
                    let _ = tell.send(line);
                };
                loop {
                    let taken = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&at) = misses.get(taken) else {
                        break;
                    };
                    let done = prover.prove(&jobs[at], (taken + 1, misses.len()), &say);
                    finished
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(at, done);
                }
            });
        }
        drop(tell);
        for line in told {
            (report.detail)(&line);
        }
    });
    let finished = finished
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    for (at, done) in finished {
        let (reading, output) = done?;
        let job = &jobs[at];
        if let Some(store) = &store {
            if reading.complete() && reading.failed() == 0 {
                let record = Conclusion {
                    key: &job.key,
                    discharger: Discharger::Tlaps,
                    subject: &job.module,
                    tool: discharge::Tool {
                        name: "tlaps".to_string(),
                        version: pins.tlaps.version.clone(),
                        sha256: pins.tlaps.sha256.clone(),
                    },
                    counts: BTreeMap::from([("obligations".to_string(), reading.proved())]),
                    output: output.as_bytes(),
                    result: serde_json::to_value(Discharged {
                        obligations: reading.obligations.values().cloned().collect(),
                    })
                    .unwrap_or(Value::Null),
                }
                .written_by(options.generator);
                if let Err(problem) = store.put(&record) {
                    (report.detail)(&format!("the discharge cache was not written: {problem}"));
                }
            }
        }
        readings[at] = Some((reading, false));
    }

    // D4, after tlapm runs; what a clock ended is undecided (docs/adr/0217,
    // D3), never a failure.
    let mut incomplete: Vec<String> = Vec::new();
    let mut undecided: Vec<String> = Vec::new();
    for (job, done) in jobs.iter().zip(&readings) {
        let Some((reading, cached)) = done else {
            continue;
        };
        let failures = reading.failures(&job.module, &job.text);
        let unsettled = reading.undecided(&job.module, &job.text);
        if failures.is_empty() && unsettled.is_empty() {
            let from = if *cached { " (cached)" } else { "" };
            let margin = reading
                .margin()
                .map(|margin| format!(", {margin}"))
                .unwrap_or_default();
            (report.out)(&format!(
                "ok   {}: {} obligation(s) proved{margin}{from}",
                job.label,
                reading.proved()
            ));
            continue;
        }
        if failures.is_empty() {
            (report.out)(&format!(
                "??   {}: {} undecided",
                job.label,
                unsettled.len()
            ));
        } else {
            (report.out)(&format!(
                "{} {}: {} not proved",
                if job.whole { "FAIL" } else { "--  " },
                job.label,
                failures.len()
            ));
        }
        for line in failures.iter().chain(&unsettled) {
            (report.detail)(&format!("     {line}"));
        }
    }
    let mut verdicts: Vec<String> = Vec::new();
    let mut recorded: Vec<(String, u64)> = Vec::new();
    let reading = |at: &usize| readings[*at].as_ref().map(|(reading, _)| reading);
    for judging in &judged {
        if judging.read_only {
            continue;
        }
        let theorem = judging.theorem;
        let mut proved = 0u64;
        let mut whole_failures = Vec::new();
        let mut whole_undecided = Vec::new();
        for at in &judging.whole_jobs {
            let Some(read) = reading(at) else { continue };
            proved += read.proved();
            whole_failures.extend(read.failures(&jobs[*at].module, &jobs[*at].text));
            whole_undecided.extend(read.undecided(&jobs[*at].module, &jobs[*at].text));
        }
        if whole_failures.is_empty() && whole_undecided.is_empty() {
            if options.record {
                recorded.push((theorem.module.clone(), proved));
            } else if theorem.is_owed() {
                (report.out)(&format!(
                    "ok   {}: every obligation proved, {proved}, and the manifest owes it: \
                     formal theorems --only {} --record records the count and owes it no more",
                    theorem.module, theorem.module
                ));
            } else if theorem.recorded_obligations() != Some(proved) {
                verdicts.push(format!(
                    "{}: tlapm proved {proved} obligation(s), and the manifest records {}",
                    theorem.module,
                    theorem
                        .obligations
                        .as_ref()
                        .map_or_else(|| "none".to_string(), Value::to_string)
                ));
            } else {
                (report.out)(&format!(
                    "ok   {}: every obligation proved, {proved} as recorded",
                    theorem.module
                ));
            }
        }
        incomplete.extend(whole_failures);
        undecided.extend(whole_undecided);
        // The run without the part shows the part is needed by an obligation
        // the proof, and not a clock, failed; a run the guard ended is
        // undecided, and is no run that did not finish.
        let without: Vec<(&Job, &Reading)> = judging
            .without_jobs
            .iter()
            .filter_map(|at| reading(at).map(|read| (&jobs[*at], read)))
            .collect();
        let finished = without
            .iter()
            .all(|(_, read)| read.guarded.is_some() || read.finished());
        let unproved: u64 = without.iter().map(|(_, read)| read.refuted()).sum();
        let unsettled: Vec<String> = without
            .iter()
            .flat_map(|(job, read)| read.undecided(&job.label, &job.text))
            .collect();
        if !finished {
            verdicts.push(format!(
                "{}: the run without {} did not finish, so it shows nothing",
                theorem.module, theorem.without
            ));
        } else if unproved == 0 && !unsettled.is_empty() {
            undecided.extend(unsettled);
        } else if unproved == 0 {
            verdicts.push(format!(
                "{}: with {} taken out of {} every obligation is still proved, so the proof \
                 shows nothing it needs {} for (docs/adr/0179, D4)",
                theorem.module, theorem.without, theorem.invariant.name, theorem.without
            ));
        } else {
            (report.out)(&format!(
                "ok   {}: without {}, {unproved} obligation(s) unproved, as they must be",
                theorem.module, theorem.without
            ));
        }
    }
    if options.record && !recorded.is_empty() {
        let written =
            record_obligations(&text, &recorded).map_err(|problem| declaration(vec![problem]))?;
        std::fs::write(manifest_path, written).map_err(|e| FormalError::ToolUnavailable {
            tool: "the manifest's file".to_string(),
            detail: format!("cannot write {shown}: {e}"),
        })?;
        for (module, count) in &recorded {
            let was_owed = judged
                .iter()
                .any(|judging| judging.theorem.module == *module && judging.theorem.is_owed());
            let owed_no_more = if was_owed {
                ", and it is owed no more"
            } else {
                ""
            };
            (report.out)(&format!(
                "recorded {module}: {count} obligation(s){owed_no_more}"
            ));
        }
    }
    for verdict in &verdicts {
        (report.out)(&format!("FAIL {verdict}"));
    }
    if !incomplete.is_empty() {
        return Err(FormalError::ProofIncomplete {
            manifest: shown.clone(),
            failures: incomplete,
        });
    }
    if !verdicts.is_empty() {
        return Err(FormalError::Verdict {
            manifest: shown.clone(),
            runs: judged.len() * 2,
            failures: verdicts,
        });
    }
    if !undecided.is_empty() {
        for line in &undecided {
            (report.out)(&format!("??   {line}"));
        }
        return Err(FormalError::Undecided {
            manifest: shown.clone(),
            undecided,
        });
    }
    let proved = judged.len() - owed;
    (report.out)(&if owed == 0 {
        "every theorem is proved".to_string()
    } else if proved == 0 {
        format!("no theorem is proved: {owed} owed, each read by SANY and proved by no run")
    } else {
        format!("every theorem not owed is proved: {proved} proved, {owed} owed and read by SANY")
    });
    Ok(())
}

/// The standard modules of the pinned Apalache, each by its file name and
/// text.
fn apalache_modules(pin: &toolchain::ApalachePin) -> Result<Vec<(String, String)>, FormalError> {
    let dir = toolchain::admitted_apalache_modules(pin)?;
    modules_in(&dir, "Apalache's standard modules")
}

/// The standard modules of proofs of the pinned TLAPS (`TLAPS`,
/// `NaturalsInduction`, ..), each by its file name and text: what tlapm
/// finds in its own library, and SANY only beside a module.
fn proof_library(pin: &TlapsPin) -> Result<Vec<(String, String)>, FormalError> {
    let dir = toolchain::tlaps_library(&toolchain::tlaps_place(pin)?);
    modules_in(&dir, "the standard modules of TLAPS")
}

/// Each `.tla` of `dir` by its file name and text, `what` naming them where
/// one cannot be read.
fn modules_in(dir: &Path, what: &str) -> Result<Vec<(String, String)>, FormalError> {
    let mut modules = Vec::new();
    for path in models::files_with(dir, "tla") {
        let Some(name) = path.file_name() else {
            continue;
        };
        let text = std::fs::read_to_string(&path).map_err(|e| FormalError::ToolUnavailable {
            tool: what.to_string(),
            detail: format!("cannot read {}: {e}", path.display()),
        })?;
        modules.push((name.to_string_lossy().into_owned(), text));
    }
    Ok(modules)
}

/// The modules of `proof_library`, the files of the standard modules of
/// proofs, that the modules `roots` read among those of `library`: each one
/// the closure of a root reaches through the library's modules and its own,
/// but one `library` holds itself and a standard module SANY holds
/// (`super::requires::TLC_MODULES`), which SANY reads before a module
/// beside it. tlapm finds them in its library; SANY, run alone, reads them
/// beside the module it reads.
fn proof_library_read(
    library: &Library,
    roots: &[String],
    proof_library: &[(String, String)],
) -> Vec<(String, String)> {
    let named = |file: &str| file.strip_suffix(".tla").map(str::to_string);
    let mut with = library.clone();
    for (file, text) in proof_library {
        if let Some(name) = named(file) {
            if !with.read.contains_key(&name) {
                with.add(&name, text);
            }
        }
    }
    let reached = with.reads(roots);
    proof_library
        .iter()
        .filter(|(file, _)| {
            named(file).is_some_and(|name| {
                reached.contains(&name)
                    && !library.read.contains_key(&name)
                    && !requires::TLC_MODULES.contains(&name.as_str())
            })
        })
        .cloned()
        .collect()
}

/// Read every module of the skeletons of each theorem of `owed`, the whole
/// proof's and the run's without its part, with SANY alone and prove nothing
/// (docs/adr/0179, "Amended 2026-12-14: a theorem written and never proved is
/// owed"): each skeleton in a directory of its own, staged as a run of tlapm
/// is (the modules of `formal`, the semantics as tlapm reads it, those the
/// manifest imports, Apalache's standard modules where a module reads one),
/// with the standard modules of proofs its modules read beside them
/// ([`proof_library_read`]), each module by a process of its own, as many at
/// once as the budget runs tlapm, each given the memory of one. Each
/// theorem's line and each module's go to `report`.
fn read_owed(
    owed: &[&Judged<'_>],
    (formal, imported): (&Path, &[(String, String)]),
    library: &Library,
    pins: &toolchain::Toolchain,
    budget: Budget,
    report: &mut Report<'_>,
) -> Result<models::Parsed, FormalError> {
    let admitted = tlc::Admitted::pinned(pins, false)?;
    let proofs = proof_library(&pins.tlaps)?;
    let memory = tlc::Memory::of_total(budget.megabytes);
    let mut apalache: Option<Vec<(String, String)>> = None;
    let mut parsed = models::Parsed::default();
    for judging in owed {
        let theorem = judging.theorem;
        (report.out)(&format!(
            "owed {}: {}; not proved, its skeletons read by SANY",
            theorem.module,
            theorem.owed.as_deref().unwrap_or_default()
        ));
        let roots = theorem.generated_modules();
        for (skeleton, whole) in [(&judging.whole, true), (&judging.without, false)] {
            let with = with_skeleton(library, skeleton);
            let mut extra = skeleton.files();
            extra.extend(proof_library_read(&with, &roots, &proofs));
            if roots.iter().any(|root| reads_apalache(&with, root)) {
                if apalache.is_none() {
                    apalache = Some(apalache_modules(&pins.apalache)?);
                }
                extra.extend(apalache.iter().flatten().cloned());
            }
            extra.extend(imported.iter().cloned());
            let work = WorkDir::new("sany")?;
            stage_modules(formal, work.path(), &extra, Reader::Prover)?;
            let at_once = budget.jobs.get().min(roots.len()).max(1);
            let answers = models::read_at_once(&roots, at_once, |module| {
                tlc::parse(admitted.tools(), work.path(), module, memory)
            });
            let shown: Vec<String> = roots
                .iter()
                .map(|module| {
                    if whole {
                        format!("{module}.tla")
                    } else {
                        format!("{module}.tla (without {})", theorem.without)
                    }
                })
                .collect();
            let read = models::judged_reads(&shown, answers, report)?;
            parsed.read += read.read;
            parsed.refused.extend(read.refused);
        }
    }
    Ok(parsed)
}

/// Write each skeleton into `dir`, the run without a part into a directory
/// of its own beside it, and prove nothing. Each directory is staged as a run
/// of tlapm is ([`stage_modules`]): the modules of `formal`, the semantics as
/// tlapm reads it and the skeleton's modules, so that tlapm can be run in it
/// as the judge runs it.
fn emit(
    dir: &Path,
    (formal, imported): (&Path, &[(String, String)]),
    judged: &[Judged<'_>],
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    // The modules the manifest imports are not in `formal`, so each skeleton's
    // directory holds them beside its own (docs/adr/0220).
    let write = |into: &Path, skeleton: &Skeleton| -> Result<(), FormalError> {
        std::fs::create_dir_all(into).map_err(|e| FormalError::ToolUnavailable {
            tool: "the skeleton's directory".to_string(),
            detail: format!("cannot write into {}: {e}", into.display()),
        })?;
        let mut extra = skeleton.files();
        extra.extend(imported.iter().cloned());
        stage_modules(formal, into, &extra, Reader::Prover)
    };
    for judging in judged {
        let theorem = judging.theorem;
        write(dir, &judging.whole)?;
        let without: PathBuf = dir.join(format!("{}Without{}", theorem.module, theorem.without));
        write(&without, &judging.without)?;
        (report.out)(&format!(
            "wrote {}: {} module(s), and the run without {} in {}",
            theorem.module,
            judging.whole.modules.len(),
            theorem.without,
            without.display()
        ));
    }
    (report.out)(&format!(
        "each directory holds the modules of {}, those the manifest imports and the semantics \
         as tlapm reads them: run tlapm in it, with -I naming Apalache's standard modules \
         where a module reads Variants",
        formal.display()
    ));
    Ok(())
}

/// `text` with the count of proved obligations of each named theorem set,
/// and nothing else of it moved: the count is replaced where the theorem
/// records one, and written after its `"without"` where it records none.
/// A theorem the manifest owes is owed no more once a run proved it whole
/// (docs/adr/0179, "Amended 2026-12-14: a theorem written and never proved
/// is owed"), so its `"owed"` is taken out with what precedes it, and then
/// its count is written. What is written is read back and must be the
/// manifest with those changes.
pub fn record_obligations(text: &str, counts: &[(String, u64)]) -> Result<String, String> {
    let mut written = text.to_string();
    for (module, count) in counts {
        written = edited_theorem(
            &written,
            module,
            |theorem| {
                if let Some(fields) = theorem.as_object_mut() {
                    fields.remove("owed");
                }
            },
            owed_edits(&written),
            "its owed",
        )?;
        written = edited_theorem(
            &written,
            module,
            |theorem| theorem["obligations"] = Value::from(*count),
            obligation_edits(&written, *count),
            "its count",
        )?;
    }
    Ok(written)
}

/// `written` with the one theorem of the manifest whose module is `module`
/// changed as `change` changes its value: the one of `edits` that reads back
/// as the manifest so changed, or `written` where `change` changes nothing.
/// Refused where the manifest does not declare that theorem once, or where
/// another count of `edits` than one reads back so, `what` naming what they
/// write.
fn edited_theorem(
    written: &str,
    module: &str,
    change: impl Fn(&mut Value),
    edits: Vec<String>,
    what: &str,
) -> Result<String, String> {
    let current: Value =
        serde_json::from_str(written).map_err(|e| format!("not a models manifest: {e}"))?;
    let mut expected = current.clone();
    let mut named = 0usize;
    let theorems = expected
        .get_mut("models")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .flat_map(|model| {
            model
                .get_mut("theorems")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
        });
    for theorem in theorems {
        if theorem.get("module").and_then(Value::as_str) == Some(module) {
            change(theorem);
            named += 1;
        }
    }
    if named != 1 {
        return Err(format!(
            "{module}: {named} theorems of that module in the manifest"
        ));
    }
    if expected == current {
        return Ok(written.to_string());
    }
    let fitting: Vec<String> = edits
        .into_iter()
        .filter(|edited| serde_json::from_str::<Value>(edited).is_ok_and(|read| read == expected))
        .collect();
    match <[String; 1]>::try_from(fitting) {
        Ok([edited]) => Ok(edited),
        Err(fitting) => Err(format!(
            "{module}: {} places in the manifest's text take {what}",
            fitting.len()
        )),
    }
}

/// Every edit of `text` that takes out one `"owed": ".."`: the key and its
/// string, with the comma before it where one is (the whitespace between
/// them too), and with the comma after it and the whitespace that follows
/// where it is the first of its object.
fn owed_edits(text: &str) -> Vec<String> {
    let mut edits = Vec::new();
    let key = "\"owed\": \"";
    for (at, _) in text.match_indices(key) {
        let Some(end) = string_end(text, at + key.len() - 1) else {
            continue;
        };
        let before = text[..at].trim_end();
        let (from, to) = if before.ends_with(',') {
            (before.len() - 1, end)
        } else {
            let after = &text[end..];
            let Some(rest) = after.trim_start().strip_prefix(',') else {
                continue;
            };
            let gap = after.len() - rest.len();
            let rest_gap = rest.len() - rest.trim_start().len();
            (at, end + gap + rest_gap)
        };
        let mut edited = text.to_string();
        edited.replace_range(from..to, "");
        edits.push(edited);
    }
    edits
}

/// The byte just past the JSON string of `text` whose opening quote is at
/// `quote`, an escaped quote read as within it; none where it does not end.
fn string_end(text: &str, quote: usize) -> Option<usize> {
    let mut escaped = false;
    for (at, byte) in text.bytes().enumerate().skip(quote + 1) {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => return Some(at + 1),
            _ => {}
        }
    }
    None
}

/// Every edit of `text` that sets one count of obligations to `count`:
/// each recorded count replaced, and a count written after each
/// `"without": ".."`.
fn obligation_edits(text: &str, count: u64) -> Vec<String> {
    let mut edits = Vec::new();
    let key = "\"obligations\": ";
    for (at, _) in text.match_indices(key) {
        let digits_at = at + key.len();
        let digits = text[digits_at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .count();
        if digits > 0 {
            let mut edited = text.to_string();
            edited.replace_range(digits_at..digits_at + digits, &count.to_string());
            edits.push(edited);
        }
    }
    let without = "\"without\": \"";
    for (at, _) in text.match_indices(without) {
        let value_at = at + without.len();
        if let Some(close) = text[value_at..].find('"') {
            let mut edited = text.to_string();
            edited.insert_str(value_at + close + 1, &format!(", \"obligations\": {count}"));
            edits.push(edited);
        }
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUMMARY: &str = "---- summary of module \"MutexProofStepAcquire\" ----\n\
                           obligations_count = 3\n\
                           missing_proofs_count = 0\n\
                           omitted_proofs_count = 0\n";

    /// A module of a step, whose obligations the messages below place.
    const STEP: &str = "---- MODULE MutexProofStepAcquire ----\n\
                        EXTENDS MutexProofBase\n\
                        THEOREM StepAcquire == Inv /\\ Next => Inv'\n\
                        <1>1. TypeOK'\n\
                        \x20 BY DEF TypeOK\n\
                        <1>2. Owner'\n\
                        \x20 BY DEF Owner\n\
                        <1>3. QED\n\
                        \x20 BY <1>1, <1>2\n\
                        ====\n";

    fn block(fields: &[(&str, &str)]) -> String {
        let mut text = String::from("@!!BEGIN\n");
        for (name, value) in fields {
            text.push_str(&format!("@!!{name}:{value}\n"));
        }
        text.push_str("@!!END\n");
        text
    }

    /// Three obligations: the first proved after being reported to be
    /// proved, the second in the status `second`, failed by Zenon, which
    /// gave the reason `false`, the third trivial; and a warning.
    fn messages(second: &str) -> String {
        messages_with(second, "false")
    }

    /// The obligations of [`messages`], the second's reason `reason`.
    fn messages_with(second: &str, reason: &str) -> String {
        [
            block(&[("type", "obligationsnumber"), ("count", "3")]),
            block(&[
                ("type", "obligation"),
                ("id", "1"),
                ("loc", "4:1:5:15"),
                ("status", "to be proved"),
            ]),
            block(&[
                ("type", "obligation"),
                ("id", "1"),
                ("loc", "4:1:5:15"),
                ("status", "proved"),
                ("prover", "smt"),
                ("meth", "timeout: 5"),
                ("already", "false"),
            ]),
            block(&[
                ("type", "obligation"),
                ("id", "2"),
                ("loc", "6:1:7:12"),
                ("status", second),
                ("prover", "zenon"),
                ("reason", reason),
            ]),
            block(&[
                ("type", "obligation"),
                ("id", "3"),
                ("loc", "8:1:9:15"),
                ("status", "trivial"),
            ]),
            block(&[("type", "warning"), ("msg", "a warning")]),
        ]
        .concat()
    }

    fn read(summary: &str, messages: &str, status: Option<i32>) -> Reading {
        read_output(
            TlapsOutput::Toolbox,
            &Printed {
                summary,
                messages,
                status,
                signal: None,
            },
        )
    }

    /// A reading of a proving run `signal` ended, whose summary is
    /// `SUMMARY`.
    fn read_ended(messages: &str, signal: i32) -> Reading {
        read_output(
            TlapsOutput::Toolbox,
            &Printed {
                summary: SUMMARY,
                messages,
                status: None,
                signal: Some(signal),
            },
        )
    }

    /// Turns red if the reader loses an obligation's last status, takes a
    /// status reported before the last for it, counts a trivial obligation
    /// as unproved, or reads a warning as an error.
    #[test]
    fn the_toolbox_messages_are_read_to_each_obligations_last_status() {
        let reading = read(SUMMARY, &messages("proved"), Some(0));
        assert_eq!(reading.count, Some(3));
        assert_eq!(reading.obligations.len(), 3);
        assert_eq!(reading.obligations[&1].status, "proved");
        assert_eq!(reading.obligations[&1].line, 4);
        assert_eq!(reading.proved(), 3);
        assert_eq!(reading.failed(), 0);
        assert!(reading.errors.is_empty(), "{:?}", reading.errors);
        assert!(reading.complete());
        assert_eq!(reading.failures("M", STEP), Vec::<String>::new());
    }

    /// Turns red if a failed obligation is not named by its module, the
    /// theorem and the step its line stands in, or loses the reason a back
    /// end gave.
    #[test]
    fn a_failed_obligation_is_named_by_its_module_theorem_and_step() {
        let reading = read(SUMMARY, &messages("failed"), Some(0));
        assert!(reading.complete(), "a failure is a finished obligation");
        assert_eq!(reading.proved(), 2);
        assert_eq!(reading.failed(), 1);
        assert_eq!(reading.obligations[&2].reason.as_deref(), Some("false"));
        assert_eq!(
            reading.failures("MutexProofStepAcquire", STEP),
            vec![
                "MutexProofStepAcquire, theorem StepAcquire, step <1>2 (line 6): failed \
                 (zenon: false)"
                    .to_string()
            ]
        );
        assert_eq!(reading.refuted(), 1);
        assert_eq!(
            reading.undecided("MutexProofStepAcquire", STEP),
            Vec::<String>::new()
        );
    }

    /// Turns red if the line of an obligation not proved keeps the verdict
    /// of the last back end alone: each back end tlapm tried is named, in the
    /// order tried, with why it gave up and the time it was given and used,
    /// so a run tells an obligation no back end could finish in its time from
    /// one a back end gave up on; whether a clock ended it is still the last
    /// back end's to say (docs/adr/0217, D3).
    #[test]
    fn an_obligation_not_proved_names_every_back_end_tlapm_tried() {
        let failed = |prover: &str, reason: &str, meth: Option<&str>| {
            let mut fields = vec![
                ("type", "obligation"),
                ("id", "2"),
                ("loc", "6:1:7:12"),
                ("status", "failed"),
                ("prover", prover),
                ("reason", reason),
            ];
            fields.extend(meth.map(|meth| ("meth", meth)));
            block(&fields)
        };
        let tried = |last: &str| {
            [
                block(&[("type", "obligationsnumber"), ("count", "1")]),
                failed(
                    "smt",
                    "timeout",
                    Some("time-limit: 5; time-used: 5.0 (100%)"),
                ),
                block(&[
                    ("type", "obligation"),
                    ("id", "2"),
                    ("loc", "6:1:7:12"),
                    ("status", "being proved"),
                    ("prover", "zenon"),
                ]),
                failed("zenon", "false", None),
                failed(
                    "isabelle",
                    last,
                    Some("time-limit: 30; time-used: 30.1 (100%)"),
                ),
            ]
            .concat()
        };
        let named = |last: &str| {
            format!(
                "MutexProofStepAcquire, theorem StepAcquire, step <1>2 (line 6): failed (smt: \
                 timeout [time-limit: 5; time-used: 5.0 (100%)]; zenon: false; isabelle: {last} \
                 [time-limit: 30; time-used: 30.1 (100%)])"
            )
        };
        let reading = read(SUMMARY, &tried("false"), Some(0));
        assert_eq!((reading.failed(), reading.refuted()), (1, 1));
        assert_eq!(
            reading.failures("MutexProofStepAcquire", STEP),
            vec![named("false")]
        );
        assert_eq!(
            reading.undecided("MutexProofStepAcquire", STEP),
            Vec::<String>::new()
        );
        let reading = read(SUMMARY, &tried("timeout"), Some(0));
        assert_eq!((reading.failed(), reading.refuted()), (1, 0));
        assert_eq!(
            reading.failures("MutexProofStepAcquire", STEP),
            Vec::<String>::new()
        );
        assert_eq!(
            reading.undecided("MutexProofStepAcquire", STEP),
            vec![format!(
                "{}: a clock ended it, so it is undecided",
                named("timeout")
            )]
        );
        let kept = serde_json::to_value(&reading.obligations[&2]).expect("serialized");
        assert!(kept.get("tried").is_none(), "{kept}");
    }

    /// Turns red if an obligation a clock ended (tlapm's timeout of a back
    /// end, or its own of the processing) is read as a failure of the proof,
    /// if the status tlapm leaves with on it is, or if it is not named as
    /// undecided; and if a failure no clock decided is not still a failure,
    /// with tlapm's status beside it (docs/adr/0217, D3).
    #[test]
    fn an_obligation_a_clock_ended_is_undecided_and_no_failure() {
        for reason in ["timeout", "internal timeout"] {
            let reading = read(SUMMARY, &messages_with("failed", reason), Some(1));
            assert!(reading.finished(), "{reason}");
            assert_eq!(reading.failed(), 1, "{reason}");
            assert_eq!(reading.refuted(), 0, "{reason}");
            assert_eq!(
                reading.failures("MutexProofStepAcquire", STEP),
                Vec::<String>::new(),
                "{reason}"
            );
            assert_eq!(
                reading.undecided("MutexProofStepAcquire", STEP),
                vec![format!(
                    "MutexProofStepAcquire, theorem StepAcquire, step <1>2 (line 6): failed \
                     (zenon: {reason}): a clock ended it, so it is undecided"
                )]
            );
        }
        let reading = read(SUMMARY, &messages("failed"), Some(1));
        assert_eq!(
            reading.failures("M", STEP),
            vec![
                "M: tlapm ended with status 1; it printed no word of running out of memory; it \
                 printed nothing outside the toolbox's messages"
                    .to_string(),
                "M, theorem StepAcquire, step <1>2 (line 6): failed (zenon: false)".to_string()
            ]
        );
        assert_eq!(reading.undecided("M", STEP), Vec::<String>::new());
        let proved = read(SUMMARY, &messages_with("proved", "timeout"), Some(0));
        assert_eq!(proved.undecided("M", STEP), Vec::<String>::new());
    }

    /// Turns red if a run the guard ended is read as failing anything, or
    /// what it printed before the end is judged: nothing of it is decided.
    #[test]
    fn a_run_the_guard_ended_is_undecided_whole() {
        let mut reading = read(SUMMARY, &messages("failed"), None);
        reading.guarded = Some(600);
        assert_eq!(reading.failures("M", STEP), Vec::<String>::new());
        assert_eq!(
            reading.undecided("M", STEP),
            vec![
                "M: the guard ended tlapm after 600 seconds, before it finished, so nothing of it \
                 is decided"
                    .to_string()
            ]
        );
    }

    /// Turns red if z3's bound or its count of work is read of another line
    /// than the last written of the obligation, or a count is taken of an
    /// attempt before the last.
    #[test]
    fn the_bound_and_the_work_of_z3_are_read_of_its_last_attempt() {
        let written = "rlimit 30000000\nunknown\n(:added-eqs 5\n :rlimit-count 30000123\n \
                       :time 1.00)\nrlimit 30000000\nunsat\n(:rlimit-count 27816998\n \
                       :time 44.10)\n";
        assert_eq!(read_measured(written), (Some(30_000_000), Some(27_816_998)));
        assert_eq!(read_measured("rlimit 9\n"), (Some(9), None));
        assert_eq!(
            read_measured("rlimit 9\nunsat\n(:time 0.01\n :rlimit-count 7)\n"),
            (Some(9), Some(7))
        );
        assert_eq!(read_measured(""), (None, None));
    }

    /// Turns red if what the solver command wrote of an obligation is not
    /// given to it by its number, if a failure loses the work z3 spent, or if
    /// the margin is not the proved obligation z3 came nearest its bound on
    /// (one z3 spent its whole bound on was proved by another back end).
    #[test]
    fn the_work_z3_spent_is_given_to_each_obligation_and_its_margin_reported() {
        let dir = WorkDir::new("test-tlaps-measured").expect("a working directory");
        std::fs::write(
            dir.path().join("1"),
            "rlimit 30000000\nunsat\n(:rlimit-count 27816998\n :time 44.10)\n",
        )
        .expect("written");
        std::fs::write(
            dir.path().join("2"),
            "rlimit 30000000\nunknown\n(:rlimit-count 30000004)\n",
        )
        .expect("written");
        let mut reading = read(SUMMARY, &messages("failed"), Some(1));
        measure(&mut reading, dir.path());
        assert_eq!(reading.obligations[&1].rlimit, Some(30_000_000));
        assert_eq!(reading.obligations[&1].rlimit_count, Some(27_816_998));
        assert_eq!(
            reading.obligations[&3].rlimit, None,
            "a trivial one is not sent to z3"
        );
        let failures = reading.failures("M", STEP);
        assert!(
            failures.contains(
                &"M, theorem StepAcquire, step <1>2 (line 6): failed (zenon: false); z3's \
                  rlimit-count 30000004 of its rlimit 30000000"
                    .to_string()
            ),
            "{failures:#?}"
        );
        assert_eq!(
            reading.margin().as_deref(),
            Some("z3's most work 27816998 of 30000000 (92%, line 4)")
        );
        let mut by_zenon = read(SUMMARY, &messages("proved"), Some(0));
        measure(&mut by_zenon, dir.path());
        assert_eq!(
            by_zenon.margin().as_deref(),
            Some("z3's most work 27816998 of 30000000 (92%, line 4)"),
            "obligation 2, which z3 spent its whole bound on, is no margin of z3's"
        );
        let unmeasured = read(SUMMARY, &messages("proved"), Some(0));
        assert_eq!(unmeasured.margin(), None);
    }

    /// Turns red if the judge's solver command does not run z3 with the
    /// module's bound, or with the obligation's own where tlapm wrote one,
    /// loses z3's answer or its status on the way to tlapm, or does not write
    /// the bound and z3's statistics where the judge reads them, by the
    /// obligation's number; or if a path is not quoted as one word.
    #[cfg(unix)]
    #[test]
    fn the_solver_command_bounds_z3_and_writes_what_it_spent() {
        use std::os::unix::fs::PermissionsExt;
        let binary = std::env::current_exe().expect("the test binary");
        // Beside the test binary: a temporary directory may be mounted where
        // nothing is run from it.
        let dir = WorkDir::new_in(
            binary.parent().expect("the test binary's directory"),
            "test-tlaps-solver",
        )
        .expect("a working directory");
        let z3 = dir.path().join("it's z3");
        let args = dir.path().join("args");
        std::fs::write(
            &z3,
            format!(
                "#!/bin/sh\necho \"$*\" > {}\necho unsat\necho '(:rlimit-count 42'\n\
                 echo ' :time 0.01)'\nexit \"${{Z3_STATUS:-0}}\"\n",
                quoted(&args.to_string_lossy())
            ),
        )
        .expect("the stand-in for z3 is written");
        std::fs::set_permissions(&z3, std::fs::Permissions::from_mode(0o755))
            .expect("made executable");
        let measured = dir.path().join(MEASURED_DIR);
        std::fs::create_dir(&measured).expect("made");
        let command = solver_command(&z3, 10, &measured);
        assert!(command.contains("/it'\\''s z3'"), "{command}");
        let run = |obligation: &str, status: &str| {
            let file = dir.path().join("obligation.smt");
            std::fs::write(&file, obligation).expect("written");
            let out = dir.path().join("out");
            let ran = std::process::Command::new("/bin/sh")
                .arg("-c")
                .arg(format!(
                    "file={}; {command} >{}",
                    quoted(&file.to_string_lossy()),
                    quoted(&out.to_string_lossy())
                ))
                .env("Z3_STATUS", status)
                .status()
                .expect("the shell runs");
            (
                ran.code(),
                std::fs::read_to_string(&out).expect("the answer"),
                std::fs::read_to_string(&args).expect("z3's arguments"),
            )
        };
        let answer = "unsat\n(:rlimit-count 42\n :time 0.01)\n";
        let (status, out, given) = run(
            ";; Proof obligation #7\n;; Generated from M.tla\n(set-option :rlimit 6000000)\n",
            "0",
        );
        assert_eq!(status, Some(0));
        assert_eq!(out, answer);
        assert!(given.contains("rlimit=6000000 -st"), "{given}");
        assert!(given.starts_with(Z3_OPTIONS), "{given}");
        assert_eq!(
            std::fs::read_to_string(measured.join("7")).expect("what z3 spent on 7"),
            format!("rlimit 6000000\n{answer}")
        );
        let (status, out, given) = run(";; Proof obligation #8\n(assert true)\n", "3");
        assert_eq!(status, Some(3), "z3's status is the command's");
        assert_eq!(out, answer);
        assert!(given.contains("rlimit=30000000 -st"), "{given}");
        assert_eq!(
            read_measured(&std::fs::read_to_string(measured.join("8")).expect("8")),
            (Some(30_000_000), Some(42))
        );
        assert!(
            solver_command(&z3, RLIMIT_MAX / RLIMIT_UNIT + 1, &measured).contains("b=4294967295;")
        );
    }

    /// Turns red if --guard takes what is no count of seconds, none, or more
    /// than a week, or if tlapm's timeouts are stretched so little that the
    /// shortest a proof may name ends before the guard.
    #[test]
    fn the_guard_is_read_as_given_and_outlasts_every_timeout_of_tlapm() {
        assert_eq!(guard_spec("14400"), Ok(Duration::from_secs(14400)));
        assert_eq!(
            guard_spec("604800"),
            Ok(Duration::from_secs(MOST_GUARD_SECONDS))
        );
        for refused in ["0", "604801", "4h", ""] {
            assert!(guard_spec(refused).is_err(), "{refused}");
        }
        assert_eq!(stretch(Duration::from_secs(14400)), "1440000");
        let shortest = SHORTEST_TIMEOUT_HUNDREDTHS as f64 / 100.0;
        let factor: f64 = stretch(Duration::from_secs(3)).parse().expect("a number");
        assert!(shortest * factor >= 3.0);
    }

    /// Turns red if an obligation tlapm did not finish (a status of no
    /// result, or one this reader does not know) is read as finished or
    /// proved.
    #[test]
    fn an_obligation_left_in_any_other_status_is_neither_finished_nor_proved() {
        for status in ["being proved", "interrupted", "to be proved", "checked"] {
            let reading = read(SUMMARY, &messages(status), Some(0));
            assert!(!reading.complete(), "{status}");
            assert_eq!(reading.proved(), 2, "{status}");
            assert_eq!(
                reading.failures("MutexProofStepAcquire", STEP).len(),
                1,
                "{status}"
            );
        }
    }

    /// Turns red if an error's message is cut at its first line, if a line
    /// saying tlapm stopped outside any message is passed over, or if either
    /// leaves the reading complete.
    #[test]
    fn an_error_and_an_abnormal_end_make_a_reading_incomplete() {
        let error = "@!!BEGIN\n@!!type:error\n@!!url:file:///work/Apalache.tla\n\
                     @!!msg:Could not parse\nthe module at line 65\n@!!END\n";
        let reading = read(SUMMARY, &format!("{}{error}", messages("proved")), Some(0));
        assert_eq!(
            reading.errors,
            vec!["Could not parse\nthe module at line 65".to_string()]
        );
        assert!(!reading.complete());
        assert_eq!(
            reading.failures("M", STEP),
            vec!["M: tlapm: Could not parse\nthe module at line 65".to_string()]
        );

        let reading = read(
            SUMMARY,
            &format!(
                "{}Exiting because of the above error.\n",
                messages("proved")
            ),
            Some(0),
        );
        assert_eq!(
            reading.errors,
            vec!["Exiting because of the above error.".to_string()]
        );
        assert!(!reading.complete());
    }

    /// Turns red if a proof the summary reports missing or omitted is not a
    /// gap, if a run whose summary never named a count is read as having
    /// read the module, if a status other than 0 is read as a run that
    /// finished, or if an obligation counted and never reported is passed
    /// over.
    #[test]
    fn a_missing_proof_an_unread_module_and_a_failed_run_are_each_unproved() {
        let summary = format!("{SUMMARY}missing_proof_1 at line 7\nomitted_proof_1 at line 9\n");
        let reading = read(&summary, &messages("proved"), Some(0));
        assert_eq!(
            reading.gaps,
            vec![
                "missing_proof_1 at line 7".to_string(),
                "omitted_proof_1 at line 9".to_string()
            ]
        );
        assert!(!reading.complete());
        assert_eq!(reading.failures("M", STEP).len(), 2);

        let reading = read("", &messages("proved"), Some(0));
        assert!(!reading.summarized);
        assert!(!reading.complete());
        assert_eq!(reading.failures("M", STEP).len(), 1);

        let reading = read(SUMMARY, &messages("proved"), Some(3));
        assert!(!reading.complete());
        assert_eq!(
            reading.failures("M", STEP),
            vec![
                "M: tlapm ended with status 3; it printed no word of running out of memory; \
                 it printed nothing outside the toolbox's messages"
                    .to_string()
            ]
        );

        let reading = read(SUMMARY, "", Some(0));
        assert_eq!(reading.count, Some(3), "the summary's count");
        assert!(!reading.complete(), "a run that reported no obligation");
        assert_eq!(
            reading.failures("M", STEP),
            vec!["M: tlapm counted 3 obligation(s) and reported the status of 0".to_string()]
        );

        let reading = read("", "", Some(0));
        assert_eq!(reading.count, None);
        assert!(!reading.finished());
    }

    /// Turns red if a module with no proof, whose summary counts no
    /// obligation, is not a finished reading of nothing proved.
    #[test]
    fn a_module_with_no_proof_is_read_as_finished_with_nothing_proved() {
        let summary = "---- summary of module \"Mutex\" ----\nobligations_count = 0\n";
        let reading = read(summary, "", Some(0));
        assert_eq!(reading.count, Some(0));
        assert!(reading.complete());
        assert_eq!(reading.proved(), 0);
    }

    /// Turns red if a run that ran out of the memory it was given, by the
    /// exception OCaml raises or by the abort of its collector, is not told
    /// from one that failed.
    #[test]
    fn a_run_out_of_memory_is_told_apart() {
        let printed = format!(
            "{}Fatal error: exception Out_of_memory\n",
            messages("proved")
        );
        assert!(read(SUMMARY, &printed, Some(2)).out_of_memory);
        assert!(!read(SUMMARY, &messages("failed"), Some(0)).out_of_memory);
        let aborted = format!(
            "Fatal error: allocation failure during minor GC\n{}",
            messages("proved")
        );
        // OCaml's runtime aborts, so a signal (SIGABRT) ends the run.
        assert!(read(SUMMARY, &aborted, None).out_of_memory);
    }

    /// Turns red if a run a signal ended is not told by the signal's number
    /// and the name it has, or its failure line loses whether tlapm printed
    /// that it ran out of memory or the last lines it printed outside the
    /// toolbox's messages, or keeps more of them, or longer, than a reading
    /// keeps.
    #[test]
    fn a_run_a_signal_ended_says_which_and_what_it_printed_last() {
        let said: String = (1..=TAIL_LINES + 2)
            .map(|n| format!("[INFO]: line {n}\n"))
            .collect();
        let reading = read_ended(&format!("{said}{}", messages("proved")), 9);
        assert_eq!(reading.signal, Some(9));
        assert!(!reading.out_of_memory);
        assert!(!reading.complete());
        let kept: Vec<String> = (3..=TAIL_LINES + 2)
            .map(|n| format!("[INFO]: line {n}"))
            .collect();
        assert_eq!(reading.tail, kept);
        assert_eq!(
            reading.failures("M", STEP),
            [format!(
                "M: tlapm ended on signal 9 (SIGKILL: it was ended from outside, as the \
                 kernel's out-of-memory killer ends a process); it printed no word of running \
                 out of memory; the last lines it printed outside the toolbox's messages: {}",
                kept.join(" | ")
            )]
        );

        let printed = format!(
            "Fatal error: exception Out_of_memory\n{}",
            messages("proved")
        );
        assert_eq!(
            read_ended(&printed, 6).failures("M", STEP),
            [
                "M: tlapm ended on signal 6 (SIGABRT); it printed that it ran out of memory; \
                 the last lines it printed outside the toolbox's messages: Fatal error: \
                 exception Out_of_memory"
            ]
        );

        let long = "x".repeat(TAIL_WIDTH + 10);
        let reading = read_ended(&format!("{long}\n{}", messages("proved")), 77);
        assert_eq!(reading.tail, [format!("{}...", "x".repeat(TAIL_WIDTH))]);
        assert!(reading.failures("M", STEP)[0].starts_with(
            "M: tlapm ended on signal 77; it printed no word of running out of memory; "
        ));
        assert_eq!(
            read_ended(&messages("proved"), 77).failures("M", STEP),
            [
                "M: tlapm ended on signal 77; it printed no word of running out of memory; \
                 it printed nothing outside the toolbox's messages"
            ]
        );
    }

    /// Turns red if --jobs or --memory takes what is not a count, a count of
    /// none, or memory under the floor.
    #[test]
    fn jobs_and_memory_are_read_as_given_or_refused() {
        assert_eq!(jobs_spec("auto"), Ok(Jobs::Auto));
        assert_eq!(
            jobs_spec("3"),
            Ok(Jobs::Count(NonZeroUsize::new(3).expect("not zero")))
        );
        assert!(jobs_spec("0").is_err());
        assert!(jobs_spec("many").is_err());
        assert_eq!(memory_spec("auto"), Ok(ProcessMemory::Auto));
        assert_eq!(memory_spec("2048"), Ok(ProcessMemory::Megabytes(2048)));
        assert!(memory_spec("1023").is_err());
        assert!(memory_spec("2g").is_err());
    }

    /// Turns red if auto runs more processes than there are processors or
    /// memory for, fewer than one, gives a process no thread, or divides
    /// memory to under the floor.
    #[test]
    fn a_budget_divides_the_processors_and_the_memory_among_the_runs() {
        let n = |count: usize| NonZeroUsize::new(count).expect("not zero");
        assert_eq!(
            Budget::within(Jobs::Auto, ProcessMemory::Auto, n(8), 16384),
            Budget {
                jobs: n(4),
                threads: n(2),
                megabytes: 4096
            }
        );
        assert_eq!(
            Budget::within(Jobs::Auto, ProcessMemory::Auto, n(4), 1000),
            Budget {
                jobs: n(1),
                threads: n(4),
                megabytes: PROCESS_FLOOR_MB
            }
        );
        assert_eq!(
            Budget::within(
                Jobs::Count(n(3)),
                ProcessMemory::Megabytes(2048),
                n(2),
                1000
            ),
            Budget {
                jobs: n(3),
                threads: n(1),
                megabytes: 2048
            }
        );
    }

    fn pin(version: &str) -> TlapsPin {
        TlapsPin {
            version: version.to_string(),
            commit: "a".repeat(40),
            url: "https://example.org/tlaps.tar.gz".to_string(),
            sha256: "a".repeat(64),
            output: TlapsOutput::Toolbox,
        }
    }

    fn library(base: &str) -> Library {
        let mut library = Library::default();
        library.add(
            "Top",
            "---- MODULE Top ----\nEXTENDS Base, Naturals\n====\n",
        );
        library.add("Base", base);
        library.add("Other", "---- MODULE Other ----\nVARIABLE x\n====\n");
        library
    }

    /// Turns red if a key does not move with the text of a module the
    /// proved module reads, with the release of tlapm or with the standard
    /// modules of Apalache it is given, or moves with a module it does not
    /// read.
    #[test]
    fn a_key_moves_with_what_the_module_reads_and_nothing_else() {
        let base = "---- MODULE Base ----\nVARIABLE x\n====\n";
        let key = key_of(&pin("1.6.0"), "b", &library(base), "Top", None);
        assert_eq!(key, key_of(&pin("1.6.0"), "b", &library(base), "Top", None));
        let mut other = library(base);
        other.add("Other", "---- MODULE Other ----\nVARIABLE y\n====\n");
        assert_eq!(key, key_of(&pin("1.6.0"), "b", &other, "Top", None));
        let edited = "---- MODULE Base ----\nVARIABLE y\n====\n";
        assert_ne!(
            key,
            key_of(&pin("1.6.0"), "b", &library(edited), "Top", None)
        );
        assert_ne!(key, key_of(&pin("1.5.0"), "b", &library(base), "Top", None));
        assert_ne!(
            key,
            key_of(&pin("1.6.0"), "c", &library(base), "Top", None),
            "a key moves with the inputs of tlapm's build"
        );
        assert_ne!(
            key,
            key_of(&pin("1.6.0"), "b", &library(base), "Top", Some("apalache"))
        );
    }

    /// The key of each module of the skeleton of a theorem that declares the
    /// budget `budget`, or none.
    fn budgeted_keys(budget: Option<&str>) -> Vec<Key> {
        let mut declared = serde_json::json!({
            "module": "MutexProof",
            "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
            "invariant": {"name": "Inv", "parts": ["Owner"]},
            "type_invariant": "TypeOK",
            "actions": [{"name": "Acquire"}],
            "assumptions": {"module": "MutexAssumptions", "facts": ["Assumptions"]},
            "without": "Owner"
        });
        if let Some(smt) = budget {
            declared["budget"] = serde_json::json!({ "smt": smt });
        }
        let theorem: Theorem = serde_json::from_value(declared).expect("a theorem");
        let skeleton = tlaps_skeleton::print(
            "Mutex",
            &theorem,
            &["lock".to_string()],
            &tlaps_skeleton::Definitions::default(),
        );
        let mut library = Library::default();
        library.add("Mutex", "---- MODULE Mutex ----\nVARIABLE lock\n====\n");
        let library = with_skeleton(&library, &skeleton);
        skeleton
            .modules
            .iter()
            .map(|(module, _)| key_of(&pin("1.6.0"), "b", &library, module, None))
            .collect()
    }

    /// Turns red if a declared budget leaves the key of a module of the
    /// skeleton where it was, so a record proved under one bound of z3's
    /// work is reused under another, or if the same budget does not give
    /// the same keys (docs/adr/0221, D3; docs/adr/0169, D6).
    #[test]
    fn a_declared_budget_moves_the_key_of_every_module_of_the_skeleton() {
        let none = budgeted_keys(None);
        let five = budgeted_keys(Some("r5"));
        let six = budgeted_keys(Some("r6"));
        assert_eq!(five, budgeted_keys(Some("r5")));
        assert_eq!(none.len(), 3, "a base, a step and the top module");
        assert_eq!(five.len(), none.len());
        for (at, ((five, none), six)) in five.iter().zip(&none).zip(&six).enumerate() {
            assert_ne!(five, none, "module {at}");
            assert_ne!(five, six, "module {at}");
        }
    }

    /// Turns red if a module that reads a standard module of Apalache's
    /// through another, `Apalache` or `Variants`, is not given its standard
    /// modules, or one that reads neither, or a copy of one beside the
    /// manifest, is.
    #[test]
    fn a_module_reading_apalache_is_given_its_modules() {
        let mut library = Library::default();
        library.add("Typed", "---- MODULE Typed ----\nEXTENDS Apalache\n====\n");
        library.add("Proof", "---- MODULE Proof ----\nEXTENDS Typed\n====\n");
        library.add(
            "Tagged",
            "---- MODULE Tagged ----\nEXTENDS Variants\n====\n",
        );
        library.add("Plain", "---- MODULE Plain ----\nEXTENDS Naturals\n====\n");
        assert!(reads_apalache(&library, "Proof"));
        assert!(reads_apalache(&library, "Tagged"));
        assert!(!reads_apalache(&library, "Plain"));
        library.add("Variants", "---- MODULE Variants ----\n====\n");
        assert!(!reads_apalache(&library, "Tagged"));
        let mut semantics = Library::default();
        for (module, text) in crate::formal::document_model::semantics_read_by(Reader::Prover) {
            semantics.add(module, text);
        }
        assert!(reads_apalache(&semantics, "Values"));
        assert!(!reads_apalache(
            &semantics,
            crate::formal::iteration::MODULE
        ));
    }

    /// The text of `Iteration` tlapm reads states the equations of its folds,
    /// which a run of a theorem that reads it proves. Turns red if that module
    /// is not taken for one to prove, or a module of the semantics that states
    /// no theorem, or a module of the person's, is.
    #[test]
    fn the_equations_of_the_folds_are_proved_with_a_theorem_that_reads_them() {
        let mut library = Library::default();
        for (module, text) in semantics_read_by(Reader::Prover) {
            library.add(module, text);
        }
        assert!(proves_semantics(&library, crate::formal::iteration::MODULE));
        assert!(!proves_semantics(&library, "Values"));
        assert!(!proves_semantics(
            &library,
            crate::formal::iteration::DEFINED_MODULE
        ));
        library.add(
            "Lemmas",
            "---- MODULE Lemmas ----\nTHEOREM Holds == TRUE\n====\n",
        );
        assert!(!proves_semantics(&library, "Lemmas"));
    }

    /// Turns red if a module whose every obligation was proved is not read
    /// back from its record as it was proved, or if a record holding an
    /// obligation not proved is taken as a discharge.
    #[test]
    fn a_discharge_is_read_back_as_the_reading_it_kept() {
        let reading = read(SUMMARY, &messages("proved"), Some(0));
        let record = |obligations: Vec<Obligation>| {
            Conclusion {
                key: &KeyInputs::of(Discharger::Tlaps).field("module", b"M").key(),
                discharger: Discharger::Tlaps,
                subject: "M",
                tool: discharge::Tool {
                    name: "tlaps".to_string(),
                    version: "1.6.0".to_string(),
                    sha256: "a".repeat(64),
                },
                counts: BTreeMap::from([("obligations".to_string(), 3)]),
                output: b"output",
                result: serde_json::to_value(Discharged { obligations }).expect("serialized"),
            }
            .written_by(&"0".repeat(64))
        };
        let kept = record(reading.obligations.values().cloned().collect());
        let back = reading_of(&kept).expect("a discharge");
        assert_eq!(back.obligations, reading.obligations);
        assert_eq!(back.proved(), 3);
        assert!(back.complete());

        let failed = read(SUMMARY, &messages("failed"), Some(0));
        assert!(reading_of(&record(failed.obligations.values().cloned().collect())).is_none());
    }

    const MANIFEST: &str = "{\n  \"v\": 1,\n  \"models\": [\n    {\n      \"module\": \"M\",\n      \
                            \"runs\": [{\"config\": \"M.cfg\", \"without\": \"Guard\"}],\n      \
                            \"theorems\": [\n        {\"module\": \"MProof\", \"without\": \"Owner\", \
                            \"obligations\": 0}\n      ]\n    }\n  ]\n}\n";

    /// Turns red if recording a count moves anything else of the manifest's
    /// text, writes the count into a run that also names a part taken out,
    /// or records a count for a theorem the manifest does not declare.
    #[test]
    fn a_count_is_recorded_where_the_theorem_keeps_it_and_nowhere_else() {
        let written =
            record_obligations(MANIFEST, &[("MProof".to_string(), 42)]).expect("recorded");
        assert_eq!(
            written,
            MANIFEST.replace("\"obligations\": 0", "\"obligations\": 42")
        );

        let unrecorded = MANIFEST.replace(", \"obligations\": 0", "");
        let written =
            record_obligations(&unrecorded, &[("MProof".to_string(), 7)]).expect("recorded");
        assert_eq!(
            written,
            unrecorded.replace(
                "\"without\": \"Owner\"",
                "\"without\": \"Owner\", \"obligations\": 7"
            )
        );

        assert!(record_obligations(MANIFEST, &[("Nothing".to_string(), 1)]).is_err());
    }

    /// Turns red if a theorem owed and proved whole keeps its `"owed"` once
    /// its count is recorded, recording moves anything else of the text, or
    /// an `"owed"` that is the first of its theorem, or holds an escaped
    /// quote, is not taken out whole.
    #[test]
    fn a_count_recorded_of_an_owed_theorem_owes_it_no_more() {
        let owed = MANIFEST.replace(
            "\"without\": \"Owner\", ",
            "\"without\": \"Owner\", \"owed\": \"its \\\"steps\\\"\", ",
        );
        assert_ne!(owed, MANIFEST);
        let written = record_obligations(&owed, &[("MProof".to_string(), 42)]).expect("recorded");
        assert_eq!(
            written,
            MANIFEST.replace("\"obligations\": 0", "\"obligations\": 42")
        );

        let first = MANIFEST.replace(
            "{\"module\": \"MProof\", ",
            "{\"owed\": \"its steps\",\n          \"module\": \"MProof\", ",
        );
        assert_ne!(first, MANIFEST);
        let written = record_obligations(&first, &[("MProof".to_string(), 9)]).expect("recorded");
        assert_eq!(
            written,
            MANIFEST.replace("\"obligations\": 0", "\"obligations\": 9")
        );
    }

    /// Turns red if a line of progress does not name the module, its place
    /// among the modules run and the run, or, as it ends, the time it took,
    /// the obligations counted, proved, failed and ended by a clock, how the
    /// process ended, that it ran out of memory, and its peak resident memory
    /// (docs/adr/0179, "Amended 2026-12-14: a theorem written and never
    /// proved is owed").
    #[test]
    fn a_line_tells_each_run_of_tlapm_as_it_starts_and_as_it_ends() {
        assert_eq!(
            started_line("MutexProofStepAcquire", Pass::Summary, (2, 7)),
            "start MutexProofStepAcquire (2 of 7): tlapm, the run that counts"
        );
        assert_eq!(
            started_line(
                "MutexProofStepAcquire (without Owner)",
                Pass::Proving,
                (7, 7)
            ),
            "start MutexProofStepAcquire (without Owner) (7 of 7): tlapm, the run that proves"
        );
        let ran = |status: Option<i32>, signal: Option<i32>, peak_kb: Option<u64>| Ran {
            status,
            signal,
            stdout: String::new(),
            stderr: String::new(),
            guarded: false,
            peak_kb,
        };
        let counted = read(SUMMARY, "", Some(0));
        assert_eq!(
            ended_line(
                "MutexProofStepAcquire",
                Pass::Summary,
                Duration::from_millis(1300),
                &ran(Some(0), None, Some(51_200)),
                &counted,
            ),
            "ended MutexProofStepAcquire: tlapm, the run that counts, after 1.3 s: \
             3 obligation(s); status 0; peak resident 50 MB"
        );
        let mut proving = read(SUMMARY, &messages_with("failed", "timeout"), Some(1));
        if let Some(obligation) = proving.obligations.get_mut(&3) {
            obligation.status = "failed".to_string();
            obligation.reason = None;
        }
        assert_eq!(
            ended_line(
                "MutexProofStepAcquire",
                Pass::Proving,
                Duration::from_secs(95),
                &ran(Some(1), None, Some(1_048_577)),
                &proving,
            ),
            "ended MutexProofStepAcquire: tlapm, the run that proves, after 95.0 s: \
             3 obligation(s): 1 proved, 1 failed, 1 ended by a clock; status 1; \
             peak resident 1025 MB"
        );
        let mut aborted = read_ended(&messages("proved"), 6);
        aborted.out_of_memory = true;
        aborted.count = None;
        let line = ended_line(
            "DoorFlatProofStepStart",
            Pass::Proving,
            Duration::from_secs(105),
            &ran(None, Some(6), None),
            &aborted,
        );
        assert_eq!(
            line,
            format!(
                "ended DoorFlatProofStepStart: tlapm, the run that proves, after 105.0 s: \
                 no count of obligations read: 3 proved, 0 failed, 0 ended by a clock; \
                 ended on {}; it printed that it ran out of memory; no peak resident memory \
                 read",
                signals::named(6)
            )
        );
        let mut guarded = ran(None, Some(9), Some(2048));
        guarded.guarded = true;
        assert!(
            ended_line("M", Pass::Summary, Duration::ZERO, &guarded, &counted)
                .contains("; ended by the guard; peak resident 2 MB"),
            "a run the guard ended is told so"
        );
    }

    /// Turns red if a module of the library of proofs a skeleton reads is not
    /// staged beside it for SANY, one it does not read is, or one SANY holds
    /// itself or the manifest's directory holds is.
    #[test]
    fn sany_is_given_the_modules_of_proofs_a_skeleton_reads_and_no_other() {
        let mut library = Library::default();
        library.add(
            "MutexProofStepAcquire",
            "---- MODULE MutexProofStepAcquire ----\nEXTENDS MutexLemmas\n====\n",
        );
        library.add(
            "MutexLemmas",
            "---- MODULE MutexLemmas ----\nEXTENDS Naturals, NaturalsInduction, TLAPS\n====\n",
        );
        library.add("Kept", "---- MODULE Kept ----\n====\n");
        let module = |name: &str, extends: &str| {
            (
                format!("{name}.tla"),
                format!("---- MODULE {name} ----\nEXTENDS {extends}\n====\n"),
            )
        };
        let proofs = [
            module("TLAPS", "Naturals"),
            module("NaturalsInduction", "Integers, WellFoundedInduction"),
            module("WellFoundedInduction", "Naturals"),
            module("Naturals", "Kept"),
            module("SequenceTheorems", "Sequences"),
            module("Kept", "Naturals"),
        ];
        let staged: Vec<String> =
            proof_library_read(&library, &["MutexProofStepAcquire".to_string()], &proofs)
                .into_iter()
                .map(|(file, _)| file)
                .collect();
        assert_eq!(
            staged,
            [
                "TLAPS.tla",
                "NaturalsInduction.tla",
                "WellFoundedInduction.tla"
            ]
        );
    }
}
