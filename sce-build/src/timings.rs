// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a generation's time goes: `sce-codegen generate --timings <FILE>`.
//!
//! A run that asks records, for each document it generates, how long each
//! phase of the generation took and how many forge documents it parsed or
//! answered from the parse it already made
//! ([`crate::forge::parser::parse_forge_with_imports`]), and appends one JSON
//! line per document to the file it names. A run that does not ask records
//! nothing: a phase is then one check of a thread-local flag.
//!
//! A timing is a fact about one run on one machine, so it is written only to
//! the file the caller names: never into a generated file, whose bytes are a
//! function of the inputs alone (docs/SCE_CODEGEN_DETERMINISM.md), never to
//! stdout, which carries the run's manifest, and never to stderr, which
//! carries its diagnostics.
//!
//! Phases do not nest: each is a stretch of the generation, named where the
//! generation runs it, and a phase met twice (a document's children are
//! emitted as it is) adds to its first entry. The forge parses are counted
//! inside whichever phase reads the document, so their time is part of the
//! phases' and is not added to the total a second time.

use std::cell::RefCell;
use std::time::{Duration, Instant};

/// What one document's generation recorded.
#[derive(Default)]
struct Recording {
    phases: Vec<(&'static str, Duration, u32)>,
    parsed: Vec<(String, Duration)>,
    reused: u64,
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

/// Note that the forge document labelled `label` was parsed, in `took`.
pub fn parsed(label: &str, took: Duration) {
    RECORDING.with(|r| {
        if let Some(recording) = r.borrow_mut().as_mut() {
            recording.parsed.push((label.to_string(), took));
        }
    });
}

/// Note that a forge document was answered from the parse already made of it.
pub fn reused() {
    RECORDING.with(|r| {
        if let Some(recording) = r.borrow_mut().as_mut() {
            recording.reused += 1;
        }
    });
}

/// Whether a run is recording timings: a parse is timed only then.
pub fn is_recording() -> bool {
    recording()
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
    phases: Vec<PhaseTime>,
    forge_parses: ForgeParses,
}

#[derive(serde::Serialize)]
struct PhaseTime {
    phase: &'static str,
    ms: f64,
    count: u32,
}

#[derive(serde::Serialize)]
struct ForgeParses {
    /// Documents parsed.
    parsed: usize,
    /// Reads answered by a parse already made.
    reused: u64,
    /// The time the parses took, inside the phases that made them.
    ms: f64,
    /// The documents whose parse took longest, longest first.
    slowest: Vec<DocumentTime>,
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
        let parse_time: Duration = recording.parsed.iter().map(|(_, took)| *took).sum();
        recording
            .parsed
            .sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Self {
            v: 1,
            kind: "timings",
            document: document.to_string(),
            total_ms: ms(total),
            phases: recording
                .phases
                .iter()
                .map(|(phase, took, count)| PhaseTime {
                    phase,
                    ms: ms(*took),
                    count: *count,
                })
                .collect(),
            forge_parses: ForgeParses {
                parsed: recording.parsed.len(),
                reused: recording.reused,
                ms: ms(parse_time),
                slowest: recording
                    .parsed
                    .iter()
                    .take(SLOWEST)
                    .map(|(document, took)| DocumentTime {
                        document: document.clone(),
                        ms: ms(*took),
                    })
                    .collect(),
            },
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
    /// stretch of it added; parses are counted beside the phases.
    #[test]
    fn a_report_adds_a_phase_met_twice_and_counts_the_parses() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let file = dir.path().join("timings.jsonl");
        {
            let _document = Document::start(file.to_string_lossy().into_owned(), "m.scxml");
            drop(phase("parse"));
            drop(phase("emit"));
            drop(phase("parse"));
            parsed("a.scxml", Duration::from_millis(3));
            parsed("b.scxml", Duration::from_millis(5));
            reused();
            reused();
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
        assert_eq!(report["forge_parses"]["parsed"], 2);
        assert_eq!(report["forge_parses"]["reused"], 2);
        assert_eq!(report["forge_parses"]["slowest"][0]["document"], "b.scxml");
        assert!(!recording(), "the recording ends with its document");
    }
}
