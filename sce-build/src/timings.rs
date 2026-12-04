// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a generation's time goes: `sce-codegen generate --timings <FILE>`.
//!
//! A run that asks records, for each document it generates, how long each
//! phase of the generation took, how many times each kind of fact about its
//! documents was computed and how many times it was given again
//! ([`crate::query::get`], docs/adr/0189, D6), and which forge documents took
//! longest to parse ([`crate::forge::parser::parse_forge_with_imports`]), and
//! appends one JSON line per document to the file it names. A run that does
//! not ask records nothing: a phase is then one check of a thread-local flag.
//!
//! A timing is a fact about one run on one machine, so it is written only to
//! the file the caller names: never into a generated file, whose bytes are a
//! function of the inputs alone (docs/SCE_CODEGEN_DETERMINISM.md), never to
//! stdout, which carries the run's manifest, and never to stderr, which
//! carries its diagnostics.
//!
//! Phases do not nest: each is a stretch of the generation, named where the
//! generation runs it, and a phase met twice (a document's children are
//! emitted as it is) adds to its first entry. A fact is computed inside
//! whichever phase asks for it, so its time is part of the phases' and is not
//! added to the total a second time; and a fact computed inside another's
//! computation is timed in both kinds. A fact whose kept value no longer held
//! is counted as computed, as it was. A run that verifies each fact it gives
//! again (`SCE_QUERY_VERIFY=1`, docs/adr/0189, D4) says so, and counts what a
//! run that does not counts: the computation made to check a fact is no
//! computation of the run's ([`unrecorded`]), though its time is in the phase
//! that asked.

use std::cell::RefCell;
use std::time::{Duration, Instant};

/// What one document's generation recorded.
#[derive(Default)]
struct Recording {
    phases: Vec<(&'static str, Duration, u32)>,
    queries: Vec<(&'static str, Queried)>,
    parsed: Vec<(String, Duration)>,
}

/// What one kind of fact cost one document's generation.
#[derive(Default)]
struct Queried {
    computed: u64,
    reused: u64,
    took: Duration,
}

impl Recording {
    /// The counts of `kind`, kept in the order each kind was first met.
    fn kind(&mut self, kind: &'static str) -> &mut Queried {
        let at = match self.queries.iter().position(|(name, _)| *name == kind) {
            Some(at) => at,
            None => {
                self.queries.push((kind, Queried::default()));
                self.queries.len() - 1
            }
        };
        &mut self.queries[at].1
    }
}

thread_local! {
    static RECORDING: RefCell<Option<Recording>> = const { RefCell::new(None) };
}

fn recording() -> bool {
    RECORDING.with(|r| r.borrow().is_some())
}

/// The generation of one document, timed from here until it is dropped,
/// when its report is appended to the file the run named. A run that exits
/// on a refusal writes no report for the document it refused.
pub struct Document {
    file: String,
    document: String,
    started: Instant,
}

impl Document {
    /// Start timing the generation of `document`, to be reported in `file`.
    pub fn start(file: String, document: &str) -> Self {
        RECORDING.with(|r| *r.borrow_mut() = Some(Recording::default()));
        Self {
            file,
            document: document.to_string(),
            started: Instant::now(),
        }
    }
}

impl Drop for Document {
    fn drop(&mut self) {
        let Some(recording) = RECORDING.with(|r| r.borrow_mut().take()) else {
            return;
        };
        let report = Report::of(&self.document, self.started.elapsed(), recording);
        let line = match serde_json::to_string(&report) {
            Ok(line) => line,
            Err(e) => {
                eprintln!(
                    "warning: the timings of {} were not written: {e}",
                    self.document
                );
                return;
            }
        };
        use std::io::Write;
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file)
            .and_then(|mut file| writeln!(file, "{line}"));
        if let Err(e) = written {
            eprintln!(
                "warning: the timings of {} were not written to {}: {e}",
                self.document, self.file
            );
        }
    }
}

/// A phase of the generation, timed until it is dropped
/// (`let _phase = timings::phase("parse");`).
#[must_use = "a phase is timed until the value is dropped"]
pub struct Phase {
    name: &'static str,
    started: Option<Instant>,
}

/// Start timing the phase `name` of the document being generated; nothing is
/// recorded when the run did not ask for timings.
pub fn phase(name: &'static str) -> Phase {
    Phase {
        name,
        started: recording().then(Instant::now),
    }
}

impl Drop for Phase {
    fn drop(&mut self) {
        let Some(started) = self.started else {
            return;
        };
        let took = started.elapsed();
        RECORDING.with(|r| {
            if let Some(recording) = r.borrow_mut().as_mut() {
                match recording
                    .phases
                    .iter_mut()
                    .find(|(name, _, _)| *name == self.name)
                {
                    Some((_, total, count)) => {
                        *total += took;
                        *count += 1;
                    }
                    None => recording.phases.push((self.name, took, 1)),
                }
            }
        });
    }
}

/// Note that a fact of the kind `kind` was computed, in `took`.
pub fn computed(kind: &'static str, took: Duration) {
    RECORDING.with(|r| {
        if let Some(recording) = r.borrow_mut().as_mut() {
            let queried = recording.kind(kind);
            queried.computed += 1;
            queried.took += took;
        }
    });
}

/// Note that a fact of the kind `kind` was given again, its reads holding.
pub fn reused(kind: &'static str) {
    RECORDING.with(|r| {
        if let Some(recording) = r.borrow_mut().as_mut() {
            recording.kind(kind).reused += 1;
        }
    });
}

/// Note that the forge document labelled `label` was parsed, in `took`: what
/// names the slowest parses beside the counts of the `parse` fact.
pub fn parsed(label: &str, took: Duration) {
    RECORDING.with(|r| {
        if let Some(recording) = r.borrow_mut().as_mut() {
            recording.parsed.push((label.to_string(), took));
        }
    });
}

/// Whether a run is recording timings: a fact is timed only then.
pub fn is_recording() -> bool {
    recording()
}

/// What `body` returns, with nothing it does recorded: the computation a run that verifies makes
/// of a fact it gives again (`crate::query`, docs/adr/0189, D4) is a check, not the run's work, so
/// a run that verifies counts what a run that does not counts. A phase or a fact timed around it
/// still takes its time.
pub(crate) fn unrecorded<T>(body: impl FnOnce() -> T) -> T {
    /// The recording taken away, put back when the body ends, by a return or a panic.
    struct Resume(Option<Recording>);
    impl Drop for Resume {
        fn drop(&mut self) {
            let recording = self.0.take();
            RECORDING.with(|r| *r.borrow_mut() = recording);
        }
    }
    let _resume = Resume(RECORDING.with(RefCell::take));
    body()
}

/// The most forge documents a report names by their parse time.
const SLOWEST: usize = 10;

/// One line of the file `--timings` names.
#[derive(serde::Serialize)]
struct Report {
    v: u32,
    kind: &'static str,
    document: String,
    total_ms: f64,
    /// Whether the run verified every fact it gave again (`SCE_QUERY_VERIFY=1`,
    /// [`crate::query::verifying`]): its times then hold each of those computations too, though
    /// its counts are those of a run that does not verify.
    verified: bool,
    phases: Vec<PhaseTime>,
    /// Each kind of fact, in the order first met.
    queries: Vec<QueryTime>,
    /// The forge documents whose parse took longest, longest first.
    slowest_parses: Vec<DocumentTime>,
}

#[derive(serde::Serialize)]
struct PhaseTime {
    phase: &'static str,
    ms: f64,
    count: u32,
}

#[derive(serde::Serialize)]
struct QueryTime {
    kind: &'static str,
    /// Times the fact was computed, a kept value that no longer held included.
    computed: u64,
    /// Times a kept value was given again.
    reused: u64,
    /// The time computing took, inside the phases that asked.
    ms: f64,
}

#[derive(serde::Serialize)]
struct DocumentTime {
    document: String,
    ms: f64,
}

fn ms(duration: Duration) -> f64 {
    (duration.as_secs_f64() * 1e6).round() / 1e3
}

impl Report {
    fn of(document: &str, total: Duration, mut recording: Recording) -> Self {
        recording
            .parsed
            .sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Self {
            v: 2,
            kind: "timings",
            document: document.to_string(),
            total_ms: ms(total),
            verified: crate::query::verifying(),
            phases: recording
                .phases
                .iter()
                .map(|(phase, took, count)| PhaseTime {
                    phase,
                    ms: ms(*took),
                    count: *count,
                })
                .collect(),
            queries: recording
                .queries
                .iter()
                .map(|(kind, queried)| QueryTime {
                    kind,
                    computed: queried.computed,
                    reused: queried.reused,
                    ms: ms(queried.took),
                })
                .collect(),
            slowest_parses: recording
                .parsed
                .iter()
                .take(SLOWEST)
                .map(|(document, took)| DocumentTime {
                    document: document.clone(),
                    ms: ms(*took),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run that does not ask records nothing, so a phase costs it no clock.
    #[test]
    fn a_phase_outside_a_timed_document_records_nothing() {
        let phase = phase("parse");
        assert!(phase.started.is_none());
    }

    /// Each phase is reported once, in the order it was first met, with every
    /// stretch of it added; each kind of fact is counted beside the phases, in
    /// the order it was first met, and the slowest parses are named.
    #[test]
    fn a_report_adds_a_phase_met_twice_and_counts_each_kind_of_fact() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let file = dir.path().join("timings.jsonl");
        {
            let _document = Document::start(file.to_string_lossy().into_owned(), "m.scxml");
            drop(phase("parse"));
            drop(phase("emit"));
            drop(phase("parse"));
            computed("parse", Duration::from_millis(3));
            parsed("a.scxml", Duration::from_millis(3));
            computed("imports", Duration::from_millis(1));
            computed("parse", Duration::from_millis(5));
            parsed("b.scxml", Duration::from_millis(5));
            reused("parse");
            reused("parse");
            reused("imports");
        }
        let written = std::fs::read_to_string(&file).expect("the report is written");
        let report: serde_json::Value =
            serde_json::from_str(written.trim_end()).expect("one JSON line");
        assert_eq!(report["kind"], "timings");
        assert_eq!(report["document"], "m.scxml");
        let phases: Vec<(&str, u64)> = report["phases"]
            .as_array()
            .expect("phases")
            .iter()
            .map(|p| (p["phase"].as_str().unwrap(), p["count"].as_u64().unwrap()))
            .collect();
        assert_eq!(phases, [("parse", 2), ("emit", 1)]);
        let queries: Vec<(&str, u64, u64, f64)> = report["queries"]
            .as_array()
            .expect("queries")
            .iter()
            .map(|q| {
                (
                    q["kind"].as_str().unwrap(),
                    q["computed"].as_u64().unwrap(),
                    q["reused"].as_u64().unwrap(),
                    q["ms"].as_f64().unwrap(),
                )
            })
            .collect();
        assert_eq!(queries, [("parse", 2, 2, 8.0), ("imports", 1, 1, 1.0)]);
        assert_eq!(report["slowest_parses"][0]["document"], "b.scxml");
        assert_eq!(report["slowest_parses"][1]["document"], "a.scxml");
        assert!(!recording(), "the recording ends with its document");
    }
}
