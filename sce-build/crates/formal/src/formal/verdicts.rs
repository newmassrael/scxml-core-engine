// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of one machine's properties (docs/adr/0115, D15): every guarantee
//! of a properties document judged by TLC over the machine's model and the
//! exploration, and the verdict of each, which never says more than was
//! judged.
//!
//! | Verdict | Said when |
//! |---|---|
//! | *holds of the whole space* | every reachable state was explored and no bound was reached |
//! | *holds within* | explored, and these bounds were reached |
//! | *violated* | a run breaks it, under the assumptions |
//! | *vacuous* | it holds though a part of it is made stronger: it passes for nothing |
//! | *not judged within this bound* | a guarantee of progress whose every fair behaviour ends where a bound decides it |
//! | *not judged* | the search did not answer, or a bound cut what it would decide |
//!
//! A bound is not an assumption: a behaviour that ends where a bound refuses
//! its next step is neither proof nor violation of a progress property, so
//! each progress guarantee is written so that such a behaviour cannot break it
//! ([`super::properties`]), and one that holds so holds within the bound.
//! Where every fair behaviour ends so, no behaviour is left to show what the
//! guarantee or a part of it made stronger says, and it is judged neither
//! held nor vacuous, but not within the bound ([`vacuous_by`]).
//!
//! Every machine is also held to one property no document states: every
//! macrostep ends, so there is always a next observation. A machine whose
//! macrostep does not end is violated under every properties document.
//!
//! Where the properties assume that the environment waits for the machine to
//! settle (`<sce:arrival when="settled"/>`), no count of arrivals bounds the
//! search: the capacities of the queues do, and a step that would pass one
//! the document declares is a violation, since the runtime refuses it, while
//! one it does not declare is a bound reached. The machine is then also held
//! to settling again, with the run to the cycle where it does not, and the
//! assumption is listed with every verdict as not discharged.
//!
//! A step of a `sce-static` document's machine whose computation leaves
//! TLC's integers is withheld (docs/adr/0156, D17): the search names the
//! bound `integer-range` where it withheld one, and a document that writes a
//! literal TLC cannot hold is run by no TLC at all, the literal named, since
//! TLC refuses such a numeral where it reads the module.
//!
//! A violation TLC finds is a run, and the judgement holds it as a scenario
//! every lane replays (D8's converse; [`super::behaviour`]): the run is read
//! from the behaviour TLC reports, and a violation whose behaviour cannot be
//! read as one is not judged, since no lane could show it is the code's. A
//! `<sce:possible>` that holds has a witness, the run TLC finds to a state
//! where its condition holds, held the same way.
//!
//! Asked for its coverage, the judge also alters the machine in each way of a
//! closed list ([`super::coverage`]) and judges every guarantee that held
//! again over each altered machine: a guarantee no alteration breaks says
//! nothing of what the machine does, and is refused by name; an alteration no
//! guarantee notices is listed.
//!
//! A judgement is of exactly one machine, one properties document with its
//! observers, one exploration and one judge, by their digests ([`Digests`]),
//! and is recorded with them (`schemas/sce-formal-verdicts.v1.schema.json`).
//! A recorded judgement of other digests is none: [`read_record`] refuses it,
//! naming each digest that moved.

use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::document_flat::NO_OVERFLOW;
use super::document_model::{DocumentModel, ModelTables, SEMANTICS_MODULES};
use super::iteration::Reader;
use super::json_object::UnexploredMember;
use super::models::{
    read_roots, semantics_extend_apalache, Carrying, Over, ParseRoot, Parsed, Report,
};
use super::properties::{
    Check, ChildModel, Documents, Guarantee, Judged, PropertiesModule, Spec, Strengthened,
    COPIES_NO_OVERFLOW, HAND_OFF_BOUND, INTEGER_RANGE, MACROSTEPS_END, SENT_COUNTS_UNHELD,
    SETTLES_AGAIN, WITHIN_HAND_OFFS, WITHIN_INTEGER_RANGE, WITHIN_MOST,
};
use super::run_store::{self, RunStore};
use super::{behaviour, coverage, tlc, toolchain, FormalError, WorkDir};
use crate::run_trace::{Fired, RunTrace};
use states::{Found, StateCheck};
use together::{Outcome, Planned};

pub mod composition;
pub mod deployment;
pub(crate) mod states;
pub(crate) mod together;

/// The surface's stability (`SCE_WIRE_CONTRACTS.md`), which the header of
/// `schemas/sce-formal-verdicts.v1.schema.json` repeats.
pub const VERDICTS_SCHEMA_STATUS: &str = "pre-release";

/// What a verdicts record names itself.
pub const RECORD: &str = "sce-formal-verdicts";

/// The version of the record's format this judge writes and reads.
pub const VERSION: u32 = 1;

/// The digests a judgement is of: the lowercase hex sha256 of the machine (its
/// document, with the features it is built with where the exploration names
/// them), of the properties document with each observer's, of the
/// exploration, and of the judge (the pinned TLC, Java runtime and Apalache,
/// this generator's sources and the semantics it writes models against).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Digests {
    pub machine: String,
    pub properties: String,
    pub exploration: String,
    pub tool: String,
}

impl Digests {
    /// The digests of `documents`, judged by the judge of the generator whose
    /// sources have the digest `generator`.
    pub fn of(generator: &str, documents: &Documents) -> Self {
        let documents = super::paths::Digests::of(documents);
        Self {
            machine: documents.machine,
            properties: documents.properties,
            exploration: documents.exploration,
            tool: tool_digest(generator),
        }
    }
}

/// The sha256 of `parts`, each led by its length, so that two sequences of
/// parts with the same bytes in other places differ.
pub(super) fn digest(parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The digest of a machine: its document's text and, where the exploration
/// names the variant judged (ADR 0057 §6), the features it is built with, each
/// once and in the order of their names, so that one variant has one digest
/// however its features are listed and two variants of one document have two;
/// and, where the exploration names processors the build's host is declared
/// to serve (docs/adr/0214, D2), their types the same way, since a send by
/// one is an output of the build that declares it and of no other. A machine
/// built with neither has the digest of its document.
pub fn machine_digest(
    text: &str,
    features: Option<&[String]>,
    host_processors: &[String],
) -> String {
    let mut parts: Vec<&[u8]> = vec![text.as_bytes()];
    if let Some(features) = features {
        let mut names: Vec<&str> = features.iter().map(String::as_str).collect();
        names.sort_unstable();
        names.dedup();
        parts.push(b"features".as_slice());
        parts.extend(names.iter().map(|name| name.as_bytes()));
    }
    if !host_processors.is_empty() {
        let mut types: Vec<&str> = host_processors.iter().map(String::as_str).collect();
        types.sort_unstable();
        types.dedup();
        parts.push(b"host-processors".as_slice());
        parts.extend(types.iter().map(|name| name.as_bytes()));
    }
    digest(&parts)
}

/// The digest of a properties document, its observers, each by the name a
/// condition reads it by, and the modules of the promise it declares the
/// machine refines (docs/adr/0156, D6), each by its name: the observers and
/// the promise are part of what the properties say. A document that declares
/// no refinement has the digest it had before refinements were declared.
pub fn properties_digest(
    text: &str,
    observers: &[(&str, &str)],
    promise: &[(&str, &str)],
) -> String {
    let mut parts: Vec<&[u8]> = vec![text.as_bytes()];
    for (id, observer) in observers {
        parts.push(id.as_bytes());
        parts.push(observer.as_bytes());
    }
    if !promise.is_empty() {
        parts.push(b"promise".as_slice());
        for (module, written) in promise {
            parts.push(module.as_bytes());
            parts.push(written.as_bytes());
        }
    }
    digest(&parts)
}

/// The digest of the judge of the generator whose sources have the digest
/// `generator`: [`judge_digest`] of the pinned tools.
pub fn tool_digest(generator: &str) -> String {
    judge_digest(generator, &toolchain::pinned())
}

/// The digest of a judge whose tools are pinned as `pins`: the TLC, by
/// everything its jar is built from, the Java runtime it runs on and the
/// Apalache whose standard modules TLC is given where a module a run reads
/// extends one, as the semantics' values do ([`reads`]; docs/adr/0156,
/// D17); the sources of the generator, which writes the models, by their
/// digest `generator`; and the modules of the semantics they extend.
fn judge_digest(generator: &str, pins: &toolchain::Toolchain) -> String {
    let tlc = pins.tlc_build().digest();
    let mut parts: Vec<&[u8]> = Vec::new();
    parts.extend_from_slice(&[
        b"tlc",
        tlc.as_bytes(),
        b"java",
        pins.java.sha256.as_bytes(),
        b"apalache",
        pins.apalache.sha256.as_bytes(),
        b"sce-codegen",
        generator.as_bytes(),
    ]);
    for (module, text) in SEMANTICS_MODULES {
        parts.push(module.as_bytes());
        parts.push(text.as_bytes());
    }
    digest(&parts)
}

/// What was said of one property, or of every macrostep ending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "kebab-case")]
pub enum Verdict {
    /// Every reachable state was explored and no bound was reached.
    HoldsOfTheWholeSpace,
    /// Explored, and these bounds of the exploration were reached.
    HoldsWithin { bounds: Vec<String> },
    /// A run breaks it, under the assumptions: TLC's account of the run, and
    /// the run as the scenario every lane replays. A violation with no run (a
    /// `<sce:possible>` lost from a reachable state) has no scenario.
    Violated {
        run: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scenario: Option<Box<RunTrace>>,
    },
    /// It holds though `part` is replaced by `by`, which makes it stronger.
    Vacuous { part: String, by: bool },
    /// A temporal guarantee of a search in which every fair behaviour ends
    /// where one of these bounds decides it: no behaviour shows what it says
    /// beyond the bound, so it is neither held nor vacuous there
    /// (docs/adr/0115, D15, the amendment of 2026-12-20).
    DecidedByBound { bounds: Vec<String> },
    /// The search did not answer, or a bound cut what it would decide.
    NotJudged { why: String },
}

impl Verdict {
    /// Whether it says the property holds, within its bounds or not.
    pub fn holds(&self) -> bool {
        matches!(
            self,
            Verdict::HoldsOfTheWholeSpace | Verdict::HoldsWithin { .. }
        )
    }
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Verdict::HoldsOfTheWholeSpace => f.write_str("holds of the whole space"),
            Verdict::HoldsWithin { bounds } => {
                write!(f, "holds within: {} reached", bounds.join("; "))
            }
            Verdict::Violated { .. } => f.write_str("violated"),
            Verdict::Vacuous { part, by } => write!(
                f,
                "vacuous: it holds though `{part}` is replaced by {by}, so it passes for \
                 nothing in that part"
            ),
            Verdict::DecidedByBound { bounds } => {
                f.write_str("not judged within this bound: the bound decides every fair run")?;
                if !bounds.is_empty() {
                    write!(f, ": {} reached", bounds.join("; "))?;
                }
                f.write_str(
                    "; raise the bound, or, where an event is assumed to keep coming, judge it \
                     where the environment waits for the machine to settle \
                     (<sce:arrival when=\"settled\"/>), which counts no arrival",
                )
            }
            Verdict::NotJudged { why } => write!(f, "not judged: {why}"),
        }
    }
}

/// The verdict of one guarantee.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertyVerdict {
    /// The `sce:req` token the guarantee states.
    pub req: String,
    /// The form it is written in.
    pub form: String,
    #[serde(flatten)]
    pub verdict: Verdict,
    /// For a `<sce:possible>` that holds, a run to a state where its
    /// condition holds, as the scenario every lane replays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witness: Option<Box<RunTrace>>,
}

impl std::fmt::Display for PropertyVerdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (<sce:{}>): {}", self.req, self.form, self.verdict)
    }
}

/// A judgement of one machine's properties, as it is recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Judgement {
    /// [`RECORD`].
    pub record: String,
    /// [`VERSION`].
    pub v: u32,
    /// The digest of the sources of the generator that judged
    /// (`sce_build::PROGRAM_SOURCE_DIGEST`), or `unavailable` on a build
    /// that could not read them: a record read apart from the run that wrote
    /// it names its producer (`SCE_WIRE_CONTRACTS.md`, policy 1).
    pub generator: String,
    pub digests: Digests,
    /// Whether every macrostep ends.
    pub macrosteps: Verdict,
    /// Under `<sce:arrival when="settled"/>`, whether the machine settles
    /// again; absent where the environment does not wait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settles: Option<Verdict>,
    /// Under `<sce:arrival when="settled"/>`, whether no step passes a
    /// capacity the document declares; absent where the environment does not
    /// wait or the document declares none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacities: Option<Verdict>,
    /// The assumptions, by the `sce:req` token each states, that no
    /// machine of SCE discharges in this judgement.
    pub not_discharged: Vec<String>,
    /// Each guarantee's verdict, in document order.
    pub verdicts: Vec<PropertyVerdict>,
    /// Each invariant's verdict of the machine's own state, by its id, in
    /// document order (docs/adr/0115, D16): apart from the guarantees, since
    /// none is a promise of the machine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invariants: Vec<PropertyVerdict>,
    /// The machine altered in each way of the closed list, and the guarantees
    /// that notice each alteration, where the judgement was asked for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage: Option<Coverage>,
    /// Each member of a JSON object of no schema the machine or its properties
    /// read, with the shapes of it no object the exploration names has: no
    /// verdict here says what is done with one (docs/adr/0163, "Amendment
    /// (2026-12-27)", V5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unexplored_members: Vec<UnexploredMember>,
}

/// What altering the machine showed of its guarantees (docs/adr/0115, D15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    /// Each alteration, in the order of the closed list.
    pub alterations: Vec<AlterationVerdict>,
}

/// One alteration of the machine and what noticed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlterationVerdict {
    /// The alteration, as [`coverage::Alteration::describe`] names it.
    pub alteration: String,
    /// The guarantees, by their `sce:req` tokens, that a run of the altered
    /// machine breaks.
    pub noticed_by: Vec<String>,
    /// Why the altered machine was not judged: it has no model, or a search
    /// did not answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_judged: Option<String>,
}

impl Coverage {
    /// The guarantees among `held` no alteration breaks, in their order.
    pub fn unbroken<'a>(&self, held: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        held.into_iter()
            .filter(|req| {
                !self
                    .alterations
                    .iter()
                    .any(|altered| altered.noticed_by.iter().any(|by| by == req))
            })
            .collect()
    }

    /// The alterations no guarantee notices and that were judged.
    pub fn unnoticed(&self) -> impl Iterator<Item = &AlterationVerdict> {
        self.alterations
            .iter()
            .filter(|altered| altered.noticed_by.is_empty() && altered.not_judged.is_none())
    }
}

impl Judgement {
    /// The record's text: the judgement as pretty JSON, one newline at the end.
    pub fn to_text(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("a judgement serialises");
        text.push('\n');
        text
    }

    /// Why the judgement is not that every property holds, as the diagnostic
    /// the judge leaves through, or `None` where each holds: a violation or a
    /// property not judged is `formal/verdict`, and, where there is none, a
    /// vacuous property is `formal/property-refused`. `document` names the
    /// properties document.
    pub fn failure(&self, document: &str) -> Option<FormalError> {
        let mut failures = Vec::new();
        if !self.macrosteps.holds() {
            failures.push(format!("{MACROSTEPS_LINE}: {}", self.macrosteps));
        }
        for (line, verdict) in self.machine_verdicts() {
            if !verdict.holds() {
                failures.push(format!("{line}: {verdict}"));
            }
        }
        failures.extend(unheld(&self.verdicts));
        failures.extend(unheld(&self.invariants));
        if !failures.is_empty() {
            return Some(FormalError::Verdict {
                manifest: document.to_string(),
                runs: self.verdicts.len()
                    + self.invariants.len()
                    + 1
                    + self.machine_verdicts().count(),
                failures,
            });
        }
        let mut refused = vacuous(&self.verdicts);
        refused.extend(vacuous(&self.invariants));
        if let Some(coverage) = &self.coverage {
            // docs/adr/0115, D16: an invariant no alteration breaks holds
            // for nothing, as a guarantee does.
            let judged = || self.verdicts.iter().chain(&self.invariants);
            let held = judged()
                .filter(|verdict| verdict.verdict.holds())
                .map(|verdict| verdict.req.as_str());
            for req in coverage.unbroken(held) {
                let form = judged()
                    .find(|verdict| verdict.req == req)
                    .map_or("", |verdict| verdict.form.as_str());
                refused.push(format!("`{req}` (<sce:{form}>): {UNBROKEN}"));
            }
        }
        (!refused.is_empty()).then(|| FormalError::PropertyRefused {
            document: document.to_string(),
            refusals: refused,
        })
    }

    /// The verdicts of the machine the environment that waits brings, each
    /// with the line it is reported on: whether it settles again, and whether
    /// it keeps within the capacities declared.
    fn machine_verdicts(&self) -> impl Iterator<Item = (&'static str, &Verdict)> {
        [
            (SETTLES_LINE, &self.settles),
            (CAPACITIES_LINE, &self.capacities),
        ]
        .into_iter()
        .filter_map(|(line, verdict)| verdict.as_ref().map(|verdict| (line, verdict)))
    }

    /// Each scenario the judgement holds, by the name of the file a lane
    /// reads it from: `macrosteps.scenario.json` for a macrostep that does
    /// not end, `settles.scenario.json` for a machine that does not settle
    /// again, `capacities.scenario.json` for a step that passes a declared
    /// capacity, and `<req>.scenario.json` for a guarantee's violation or
    /// witness.
    pub fn scenarios(&self) -> Vec<(String, &RunTrace)> {
        let mut found = Vec::new();
        for (name, verdict) in [
            ("macrosteps", Some(&self.macrosteps)),
            ("settles", self.settles.as_ref()),
            ("capacities", self.capacities.as_ref()),
        ] {
            if let Some(Verdict::Violated {
                scenario: Some(run),
                ..
            }) = verdict
            {
                found.push((format!("{name}.scenario.json"), &**run));
            }
        }
        // docs/adr/0115, D16: a violation of an invariant is a run every
        // lane replays, as a guarantee's is.
        for verdict in self.verdicts.iter().chain(&self.invariants) {
            let run = match (&verdict.verdict, &verdict.witness) {
                (
                    Verdict::Violated {
                        scenario: Some(run),
                        ..
                    },
                    _,
                ) => run,
                (_, Some(run)) => run,
                _ => continue,
            };
            found.push((format!("{}.scenario.json", verdict.req), &**run));
        }
        found
    }
}

/// Each guarantee among `verdicts` that is violated or not judged, within
/// its bound or at all, as the line it is reported on: what makes a
/// judgement `formal/verdict`.
fn unheld(verdicts: &[PropertyVerdict]) -> Vec<String> {
    verdicts
        .iter()
        .filter(|verdict| {
            matches!(
                verdict.verdict,
                Verdict::Violated { .. }
                    | Verdict::DecidedByBound { .. }
                    | Verdict::NotJudged { .. }
            )
        })
        .map(PropertyVerdict::to_string)
        .collect()
}

/// Each guarantee among `verdicts` that is vacuous, as its refusal: what
/// makes a judgement with nothing unheld `formal/property-refused`.
fn vacuous(verdicts: &[PropertyVerdict]) -> Vec<String> {
    verdicts
        .iter()
        .filter(|verdict| matches!(verdict.verdict, Verdict::Vacuous { .. }))
        .map(|verdict| {
            format!(
                "`{}` (<sce:{}>): {}",
                verdict.req, verdict.form, verdict.verdict
            )
        })
        .collect()
}

/// The judgement recorded as `text`, when it is of the documents and the judge
/// `current` names; else every reason it is not read: a record of other
/// digests is no judgement of these.
pub fn read_record(text: &str, current: &Digests) -> Result<Judgement, Vec<String>> {
    let judgement: Judgement =
        serde_json::from_str(text).map_err(|e| vec![format!("is no record of verdicts: {e}")])?;
    let mut problems = Vec::new();
    if judgement.record != RECORD {
        problems.push(format!(
            "names itself {:?}, and a record of verdicts is {RECORD:?}",
            judgement.record
        ));
    }
    if judgement.v != VERSION {
        problems.push(format!(
            "is of version {}, and this judge reads {VERSION}",
            judgement.v
        ));
    }
    let recorded = &judgement.digests;
    for (what, was, is) in [
        ("machine", &recorded.machine, &current.machine),
        ("properties", &recorded.properties, &current.properties),
        ("exploration", &recorded.exploration, &current.exploration),
        ("judge", &recorded.tool, &current.tool),
    ] {
        if was != is {
            problems.push(format!(
                "judged the {what} of digest {was}, and the {what} is now of digest {is}: a \
                 verdict of another digest is none"
            ));
        }
    }
    if problems.is_empty() {
        Ok(judgement)
    } else {
        Err(problems)
    }
}

/// The line every macrostep ending is reported on.
const MACROSTEPS_LINE: &str = "every macrostep ends";

/// The line the machine settling again is reported on.
const SETTLES_LINE: &str = "the machine settles again";

/// The line the queues keeping within their declared capacities is reported
/// on.
const CAPACITIES_LINE: &str = "the queues stay within their declared capacities";

/// Write what `judgement` says, one line for every macrostep ending, one for
/// each verdict of the machine the environment that waits brings, one for the
/// assumptions not discharged, and one per guarantee and per invariant.
pub fn report(judgement: &Judgement, report: &mut Report<'_>) {
    (report.out)(&format!("{MACROSTEPS_LINE}: {}", judgement.macrosteps));
    for (line, verdict) in judgement.machine_verdicts() {
        (report.out)(&format!("{line}: {verdict}"));
        if let Verdict::Violated { run, .. } = verdict {
            (report.detail)(run);
        }
    }
    if !judgement.not_discharged.is_empty() {
        (report.out)(&format!(
            "assumed and not discharged: {}",
            judgement.not_discharged.join(", ")
        ));
    }
    for verdict in judgement.verdicts.iter().chain(&judgement.invariants) {
        (report.out)(&verdict.to_string());
        if let Verdict::Violated { run, .. } = &verdict.verdict {
            (report.detail)(run);
        }
    }
    if let Some(coverage) = &judgement.coverage {
        report_coverage(coverage, report);
    }
    for unexplored in &judgement.unexplored_members {
        (report.out)(&unexplored.to_string());
    }
}

/// Write what altering the machine showed: one line per alteration no
/// guarantee notices, and one per alteration not judged.
fn report_coverage(coverage: &Coverage, report: &mut Report<'_>) {
    (report.out)(&format!(
        "the machine altered in {} ways",
        coverage.alterations.len()
    ));
    for altered in coverage.unnoticed() {
        (report.out)(&format!("no guarantee notices: {}", altered.alteration));
    }
    for altered in &coverage.alterations {
        if let Some(why) = &altered.not_judged {
            (report.out)(&format!("not judged: {}: {why}", altered.alteration));
        }
    }
}

/// What a guarantee no alteration of the machine breaks is refused as.
pub const UNBROKEN: &str =
    "no alteration of the machine breaks it, so it says nothing of what the machine does";

/// What a judgement is asked for beside the verdicts.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'s> {
    /// Alter the machine in each way of the closed list and judge the
    /// guarantees that held over each (docs/adr/0115, D15).
    pub coverage: bool,
    /// How many of the searches a judgement plans (the graph of its states,
    /// each temporal property alone) are made at the same time, each a run
    /// of TLC of its own given an equal share of the processors and memory
    /// the judge was given (docs/adr/0115, D15, "Searches made at once"):
    /// one makes them one after another, each given the whole.
    pub at_once: NonZeroUsize,
    /// The store of runs each run is read from where it holds the run's
    /// answer, and kept in where it is made (docs/adr/0230): this machine's,
    /// where the judgement is asked to read it (`--stored`); none makes
    /// every run.
    pub stored: Option<&'s RunStore>,
}

impl Default for Asked<'_> {
    /// No coverage, one search at a time, and every run made.
    fn default() -> Self {
        Self {
            coverage: false,
            at_once: NonZeroUsize::MIN,
            stored: None,
        }
    }
}

/// Judge every guarantee of `documents` with the pinned TLC, `resources`
/// the processors and memory each run is given, and write what each is said
/// to be. The judgement names the judge by `generator`, the digest of the
/// sources of the generator it is part of.
pub fn judge(
    generator: &str,
    documents: &Documents,
    resources: tlc::Resources,
    asked: Asked<'_>,
    report_to: &mut Report<'_>,
) -> Result<Judgement, FormalError> {
    let written = super::properties::write(documents)?;
    judge_written(generator, documents, &written, resources, asked, report_to)
}

/// [`judge`] over the module `written` of `documents`' properties, which a
/// judgement that read the module first gives.
///
/// The checks are made as docs/adr/0115, D15, "One search for many checks"
/// and "Each progress check a search of its own" say ([`search`]). Every
/// check of the reachable states alone (each invariant guarantee and each
/// part of one made stronger, each `<sce:possible>` and each part of one made
/// stronger, each bound the search may reach) is decided over the one graph
/// of one run ([`states::decide`]). Every temporal property (every
/// macrostep ending, the machine settling again, each guarantee of progress),
/// judged under the fairness of the live specification, is a run of its own
/// ([`together::apart`]): TLC names none it finds broken. What a verdict shows
/// the run of is then run alone for the behaviour TLC gives: a guarantee the
/// graph found broken, a capacity passed, and the witness of each
/// `<sce:possible>` that holds. A part of a temporal guarantee made stronger,
/// which a guarantee that holds is expected to break, is run alone once its
/// guarantee holds.
pub fn judge_written(
    generator: &str,
    documents: &Documents,
    written: &PropertiesModule,
    resources: tlc::Resources,
    asked: Asked<'_>,
    report_to: &mut Report<'_>,
) -> Result<Judgement, FormalError> {
    // A document's model reads Appendix D, whose values are the pinned
    // Apalache's (docs/adr/0156, D17), so TLC is given its standard modules,
    // by the one account of what the runs read that keys their obligations
    // ([`reads`]).
    let admitted = tlc::Admitted::pinned(&toolchain::pinned(), reads(written).apalache)?;
    let tools = admitted.tools();
    let stage = WorkDir::new("properties")?;
    stage_modules(stage.path(), written)?;
    let runner = Runner {
        tools,
        sources: stage.path(),
        written,
        resources,
        stored: asked.stored,
    };

    let questions = questions(written);
    let Searched { states, found } = search(
        &questions.states,
        &questions.properties,
        &runner,
        asked.at_once,
    )
    .map_err(|unmade| unmade.said(report_to))?;
    let bounds = runner.bounds_of(&questions.bounds, &states);
    let holding = &bounds.holding;

    let macrosteps = runner.said(&found[questions.macrosteps], holding);
    (report_to.out)(&format!("{MACROSTEPS_LINE}: {macrosteps}"));
    // docs/adr/0115, D15: under the environment that waits, the machine
    // settles again, judged with the interpreter's weak fairness.
    let settles = questions.settles.map(|at| {
        let verdict = runner.said(&found[at], holding);
        (verdict, broken_head(&found[at], SETTLES_AGAIN))
    });
    let capacities = runner.capacities(&bounds)?;
    for (line, verdict) in [(SETTLES_LINE, &settles), (CAPACITIES_LINE, &capacities)] {
        if let Some((verdict, head)) = verdict {
            (report_to.out)(&format!("{line}: {verdict}"));
            show_violation(report_to, verdict, head.as_deref());
        }
    }
    if !written.assumptions.is_empty() {
        (report_to.out)(&format!(
            "assumed and not discharged: {}",
            written.assumptions.join(", ")
        ));
    }

    // docs/adr/0115, D16: each invariant of the machine's own state is judged
    // as a guarantee in the same form is, after the guarantees, and recorded
    // apart; its checks follow theirs among the questions.
    let properties: Vec<&Guarantee> = written
        .guarantees
        .iter()
        .chain(&written.invariants)
        .collect();
    let mut said = Vec::with_capacity(properties.len());
    // Whether the bound decides every fair behaviour, once it is asked.
    let mut every_run: Option<Result<bool, String>> = None;
    for (at, property) in properties.iter().enumerate() {
        let _step = super::progress::step(match at.checked_sub(written.guarantees.len()) {
            None => format!(
                "guarantee {} of {}, {}",
                at + 1,
                written.guarantees.len(),
                property.req
            ),
            Some(at) => format!(
                "invariant {} of {}, {}",
                at + 1,
                written.invariants.len(),
                property.req
            ),
        });
        let checks = &questions.guarantees[at];
        let (verdict, head) = runner.guarantee(property, checks, &states, &found, holding)?;
        let verdict = vacuous_by(
            verdict,
            &property.strengthened,
            property.escape,
            |part, stronger| -> Result<bool, FormalError> {
                Ok(match property.judged {
                    Judged::Invariant | Judged::Possible => states[checks.stronger[part]].holds(),
                    // A statement of two runs is decided on the self-composition,
                    // as its own run decides it (docs/adr/0151, D7 and D10).
                    Judged::Temporal | Judged::Refinement | Judged::Noninterference => runner
                        .alone(
                            property.judged,
                            &stronger.operator,
                            stronger.from.as_deref(),
                            holding,
                            false,
                        )?
                        .0
                        .holds(),
                })
            },
            |escape| -> Result<Result<bool, String>, FormalError> {
                // Every guarantee of the module is judged under one fairness
                // and escapes by one operator, so the answer is the module's.
                if let Some(known) = &every_run {
                    return Ok(known.clone());
                }
                let (decided, _) = runner.alone(Judged::Temporal, escape, None, holding, false)?;
                let known = every_run_decided(&decided);
                every_run = Some(known.clone());
                Ok(known)
            },
        )?;
        said.push((verdict, head));
    }
    let witnesses = runner.witnesses(&properties, &said)?;

    let mut verdicts = Vec::with_capacity(written.guarantees.len());
    let mut invariants = Vec::with_capacity(written.invariants.len());
    for (at, ((property, (verdict, head)), witnessed)) in
        properties.iter().zip(said).zip(witnesses).enumerate()
    {
        let (verdict, witness) = match witnessed {
            None => (verdict, None),
            Some(Ok(run)) => (verdict, Some(Box::new(run))),
            Some(Err(why)) => (Verdict::NotJudged { why }, None),
        };
        let judged = PropertyVerdict {
            req: property.req.clone(),
            form: property.form.to_string(),
            verdict,
            witness,
        };
        (report_to.out)(&judged.to_string());
        show_violation(report_to, &judged.verdict, head.as_deref());
        if at < written.guarantees.len() {
            verdicts.push(judged);
        } else {
            invariants.push(judged);
        }
    }

    let coverage = if asked.coverage {
        let judged: Vec<PropertyVerdict> = verdicts.iter().chain(&invariants).cloned().collect();
        let coverage = judge_coverage(documents, written, &judged, tools, resources, asked.stored)?;
        report_coverage(&coverage, report_to);
        Some(coverage)
    } else {
        None
    };

    let unexplored_members = written.unexplored_members();
    for unexplored in &unexplored_members {
        (report_to.out)(&unexplored.to_string());
    }

    Ok(Judgement {
        record: RECORD.to_string(),
        v: VERSION,
        generator: generator.to_string(),
        digests: Digests::of(generator, documents),
        macrosteps,
        settles: settles.map(|(verdict, _)| verdict),
        capacities: capacities.map(|(verdict, _)| verdict),
        not_discharged: written.assumptions.clone(),
        verdicts,
        invariants,
        coverage,
        unexplored_members,
    })
}

/// Read every module a judgement of `documents` reads with SANY alone, and
/// make no run (`sce-codegen formal properties --parse`): the modules
/// [`judge`] writes of them, staged as its runs stage them
/// ([`parse_written`]). SANY ends 0 after a semantic error, so each is
/// judged from its report ([`tlc::parse_judged`]).
pub fn parse(
    documents: &Documents,
    resources: tlc::Resources,
    report_to: &mut Report<'_>,
) -> Result<Parsed, FormalError> {
    let written = super::properties::write(documents)?;
    parse_written(&written, resources, report_to)
}

/// [`parse`] over `written`, the module of a machine's properties: each
/// root a run of [`judge_written`] names ([`roots`]) read by SANY alone,
/// over the modules it stages ([`stage_modules`]); refused as every run is
/// where the machine's model writes a literal TLC cannot hold
/// ([`beyond_tlc`]).
pub fn parse_written(
    written: &PropertiesModule,
    resources: tlc::Resources,
    report_to: &mut Report<'_>,
) -> Result<Parsed, FormalError> {
    let admitted = tlc::Admitted::pinned(&toolchain::pinned(), reads(written).apalache)?;
    if let Some(refused) = beyond_tlc(&written.module, &written.machine) {
        return Err(refused);
    }
    let stage = WorkDir::new("properties")?;
    stage_modules(stage.path(), written)?;
    read_roots(
        admitted.tools(),
        &roots(stage.path(), written, ""),
        resources,
        report_to,
    )
}

/// The root each run of a judgement of `written` names, among the modules
/// staged in `sources` ([`stage_modules`]): the properties module, and the
/// module that carries every check of its states the one graph decides
/// ([`PropertiesModule::carrying_module`]), staged for its run alone. `of`
/// begins each one's line.
pub(super) fn roots<'a>(
    sources: &'a Path,
    written: &PropertiesModule,
    of: &str,
) -> Vec<ParseRoot<'a>> {
    let questions = questions(written);
    let (carried, _) = states::asked(&questions.states);
    roots_over(
        sources,
        &written.module,
        &carried,
        |carried| written.carrying_module(carried),
        of,
    )
}

/// The root of each run over `module`, staged in `sources`: `module`
/// itself, and, where it asks any check of its states, the module
/// `carrying` writes of `carried`, the predicates the one graph of its
/// states decides, staged for its run alone, as
/// [`super::models::decided_over_graph`] stages it. `of` begins each one's
/// line.
pub(super) fn roots_over<'a>(
    sources: &'a Path,
    module: &str,
    carried: &[&str],
    carrying: impl FnOnce(&[&str]) -> (String, String),
    of: &str,
) -> Vec<ParseRoot<'a>> {
    let mut roots = vec![ParseRoot {
        sources,
        module: module.to_string(),
        beside: Vec::new(),
        shown: format!("{of}{module}.tla"),
    }];
    if !carried.is_empty() {
        let (name, text) = carrying(carried);
        roots.push(ParseRoot {
            sources,
            beside: vec![(format!("{name}.tla"), text)],
            shown: format!("{of}{name}.tla over {}", carried.join(", ")),
            module: name,
        });
    }
    roots
}

/// Show TLC's account of `verdict` in `report_to`'s detail, where it is a
/// violation, headed by `head`, the run that found it and what it broke
/// ([`super::progress::violation_head`]), where that is known.
fn show_violation(report_to: &mut Report<'_>, verdict: &Verdict, head: Option<&str>) {
    if let Verdict::Violated { run, .. } = verdict {
        match head {
            Some(head) => (report_to.detail)(&format!("{head}\n{run}")),
            None => (report_to.detail)(run),
        }
    }
}

/// `verdict`, a guarantee's, said vacuous by the first of its parts made
/// stronger, `strengthened` in order, for which `holds` says the stronger
/// guarantee holds too, where it holds (docs/adr/0115, D15, "Vacuity"); as
/// it is otherwise. A part is asked about only while none before it held,
/// so a stronger guarantee judged by a run of its own is run no more than
/// before.
///
/// Vacuity is of the parts the author wrote, asked over the behaviours the
/// guarantee is judged of (Kupferman and Vardi 1999; Beer et al. 1997). A
/// guarantee with an `escape`, the operator that a behaviour ends where a
/// bound decides it, is judged of the fair behaviours no bound decides, and
/// so is each part of it made stronger: written `escape \/ stronger`, it
/// holds of every fair behaviour exactly where the stronger guarantee holds
/// of each one no bound decides. Where it holds, `decided` asks once whether
/// the bound decides every fair behaviour: where it does, no behaviour was
/// left to break a part made stronger, so the guarantee is neither held nor
/// vacuous but decided by the bound, the bounds it holds within named
/// (docs/adr/0115, D15, the amendment of 2026-12-20); where it does not, the
/// part plays no role in what was judged, and the guarantee is vacuous; and
/// where that was not answered, the guarantee is not judged. A part that is
/// broken shows some fair behaviour no bound decides, so the question is
/// asked of no guarantee that is not vacuous.
fn vacuous_by<'s, E>(
    verdict: Verdict,
    strengthened: &'s [Strengthened],
    escape: Option<&'s str>,
    mut holds: impl FnMut(usize, &'s Strengthened) -> Result<bool, E>,
    decided: impl FnOnce(&'s str) -> Result<Result<bool, String>, E>,
) -> Result<Verdict, E> {
    if !verdict.holds() {
        return Ok(verdict);
    }
    for (part, stronger) in strengthened.iter().enumerate() {
        if !holds(part, stronger)? {
            continue;
        }
        let vacuous = Verdict::Vacuous {
            part: stronger.part.clone(),
            by: stronger.by,
        };
        let Some(escape) = escape else {
            return Ok(vacuous);
        };
        return Ok(match decided(escape)? {
            Ok(false) => vacuous,
            Ok(true) => Verdict::DecidedByBound {
                bounds: match verdict {
                    Verdict::HoldsWithin { bounds } => bounds,
                    _ => Vec::new(),
                },
            },
            Err(why) => Verdict::NotJudged {
                why: format!(
                    "it holds though `{}` is replaced by {}, and whether the bound decides \
                     every fair run ({escape}) was not answered: {why}",
                    stronger.part, stronger.by
                ),
            },
        });
    }
    Ok(verdict)
}

/// Whether the bound decides every fair behaviour, as `verdict` says of the
/// run of the operator that a behaviour ends where it decides it, run alone
/// under the fairness the guarantees are judged with ([`vacuous_by`]): it
/// does where that holds, and does not where a fair behaviour breaks it; an
/// answer that is neither is the reason none was given.
fn every_run_decided(verdict: &Verdict) -> Result<bool, String> {
    match verdict {
        Verdict::HoldsOfTheWholeSpace | Verdict::HoldsWithin { .. } => Ok(true),
        Verdict::Violated { .. } => Ok(false),
        Verdict::NotJudged { why } => Err(why.clone()),
        Verdict::Vacuous { .. } | Verdict::DecidedByBound { .. } => Err(verdict.to_string()),
    }
}

/// Where each check a judgement of one machine asks is in the checks it is
/// made by: of the states its search reaches ([`states::decide`]), or of its
/// behaviours, each a run of its own ([`together::apart`]).
#[derive(Debug)]
struct Questions<'a> {
    /// The checks of the states.
    states: Vec<StateCheck<'a>>,
    /// The temporal properties, by the operators that state them.
    properties: Vec<&'a str>,
    bounds: BoundChecks,
    /// That every macrostep ends, among the properties.
    macrosteps: usize,
    /// Under `<sce:arrival when="settled"/>`, that the machine settles again,
    /// among the properties.
    settles: Option<usize>,
    /// Each guarantee's checks, in document order, then each invariant's of
    /// the machine's own state (docs/adr/0115, D16).
    guarantees: Vec<GuaranteeChecks>,
}

/// Where one guarantee's checks are.
#[derive(Debug, Default)]
struct GuaranteeChecks {
    /// Its own check of the states: an invariant's, or a `<sce:possible>`'s.
    state: Option<usize>,
    /// Its own temporal property, among the properties. A refinement, judged
    /// under a specification of its own, has neither.
    property: Option<usize>,
    /// Each of its parts made stronger, in order, among the checks of the
    /// states: an invariant's or a `<sce:possible>`'s. A temporal
    /// guarantee's are run alone, once it holds.
    stronger: Vec<usize>,
}

/// The place of `item` once it is added to `list`.
fn push<T>(list: &mut Vec<T>, item: T) -> usize {
    list.push(item);
    list.len() - 1
}

/// Every check a judgement of `written` asks: the bounds the search may
/// reach, every macrostep ending, the machine settling again where the
/// environment waits, and each guarantee with each part of it made stronger,
/// then each invariant of the machine's own state (docs/adr/0115, D16).
fn questions(written: &PropertiesModule) -> Questions<'_> {
    let mut states = Vec::new();
    let bounds = BoundChecks::planned(written, &mut states);
    let mut properties = Vec::new();
    let macrosteps = push(&mut properties, MACROSTEPS_END);
    let settles = written
        .arrives_settled
        .then(|| push(&mut properties, SETTLES_AGAIN));
    let guarantees = written
        .guarantees
        .iter()
        .chain(&written.invariants)
        .map(|guarantee| guarantee_checks(&mut states, &mut properties, guarantee))
        .collect();
    Questions {
        states,
        properties,
        bounds,
        macrosteps,
        settles,
        guarantees,
    }
}

/// The checks of `guarantee` added to `states` and `properties`: an
/// invariant's own and a `<sce:possible>`'s, each with its parts made
/// stronger, asked only while it holds, of the states; a temporal
/// property's own of the behaviours. A refinement is judged under a
/// specification of its own, and a temporal guarantee's parts alone.
fn guarantee_checks<'a>(
    states: &mut Vec<StateCheck<'a>>,
    properties: &mut Vec<&'a str>,
    guarantee: &'a Guarantee,
) -> GuaranteeChecks {
    let mut checks = GuaranteeChecks::default();
    let own = match guarantee.judged {
        Judged::Invariant => StateCheck::every(&guarantee.operator),
        Judged::Possible => StateCheck {
            from: guarantee.from.as_deref(),
            ..StateCheck::possible(&guarantee.operator)
        },
        Judged::Temporal => {
            checks.property = Some(push(properties, guarantee.operator.as_str()));
            return checks;
        }
        // A statement of two runs is an invariant of the self-composition,
        // decided by a run of its own (docs/adr/0151, D7 and D10).
        Judged::Refinement | Judged::Noninterference => return checks,
    };
    let at = push(states, own);
    checks.state = Some(at);
    for stronger in &guarantee.strengthened {
        let part = StateCheck {
            name: &stronger.operator,
            while_held: Some(at),
            from: stronger.from.as_deref(),
            ..own
        };
        checks.stronger.push(push(states, part));
    }
    checks
}

/// What `found` says of a guarantee judged as `judged` by a check of the
/// states, `holding` what one that holds is said to show: an invariant
/// broken is a violation whose run is not shown, which a judgement that
/// shows it runs alone for.
fn state_verdict(found: &Found, judged: Judged, holding: &Verdict) -> Verdict {
    match judged {
        Judged::Possible => possible_verdict(found.held("whether it stays possible"), holding),
        Judged::Invariant | Judged::Temporal | Judged::Refinement | Judged::Noninterference => {
            match found.held("the property") {
                Ok(true) => holding.clone(),
                Ok(false) => Verdict::Violated {
                    run: "a reachable state breaks it".to_string(),
                    scenario: None,
                },
                Err(why) => Verdict::NotJudged { why },
            }
        }
    }
}

/// Where the checks of the bounds a search may reach are among the checks
/// of the states.
#[derive(Debug, Default)]
struct BoundChecks {
    /// That no step was withheld at TLC's integers, where one can be.
    integer_range: Option<usize>,
    /// That fewer than the most events from outside came, where they are
    /// counted.
    within_most: Option<usize>,
    /// Under `<sce:arrival when="settled"/>`, that no step passes each
    /// queue's capacity, in the order of the module's capacities.
    capacities: Vec<usize>,
    /// That no count an order of sends compares reached its hold, where a
    /// guarantee of the order of sends is read and arrivals are counted
    /// (docs/adr/0214, D16).
    sent_counts: Option<usize>,
    /// That no hand-off to a child was withheld, where the machine has a
    /// child (docs/adr/0214, the amendment of 2026-12-09, S25).
    hand_offs: Option<usize>,
    /// That fewer than the most events from outside came to each child the
    /// exploration gives some, where they are counted, with the words a
    /// verdict names that bound by (docs/adr/0261, D4).
    children: Vec<(usize, String)>,
}

impl BoundChecks {
    /// The checks of the bounds a search of `written` may reach, added to
    /// `states`.
    fn planned<'a>(written: &'a PropertiesModule, states: &mut Vec<StateCheck<'a>>) -> Self {
        let integer_range = written
            .cuts()
            .then(|| push(states, StateCheck::every(WITHIN_INTEGER_RANGE)));
        let hand_offs = (!written.children.is_empty())
            .then(|| push(states, StateCheck::every(WITHIN_HAND_OFFS)));
        if written.arrives_settled {
            let capacities = written
                .capacities
                .iter()
                .map(|capacity| push(states, StateCheck::every(capacity.queue.invariant())))
                .collect();
            return Self {
                integer_range,
                within_most: None,
                capacities,
                sent_counts: None,
                hand_offs,
                children: Vec::new(),
            };
        }
        let within_most = (written.most != 0).then(|| push(states, StateCheck::every(WITHIN_MOST)));
        let sent_counts = written
            .reads_order_of_sends()
            .then(|| push(states, StateCheck::every(SENT_COUNTS_UNHELD)));
        let children = written
            .child_bounds()
            .map(|(invariant, bound)| (push(states, StateCheck::every(invariant)), bound))
            .collect();
        Self {
            integer_range,
            within_most,
            capacities: Vec::new(),
            sent_counts,
            hand_offs,
            children,
        }
    }
}

/// What the bounds of a search say.
#[derive(Debug, Clone)]
struct Bounds {
    /// What a run that holds is said to show.
    holding: Verdict,
    /// The invariant of the first capacity the document declares that a
    /// step passes, under `<sce:arrival when="settled"/>`.
    passed: Option<&'static str>,
    /// Whether the document declares a capacity, so the judgement says
    /// whether every queue keeps within it.
    declared: bool,
}

/// Judge every guarantee in `verdicts` that held over each alteration of
/// the machine of `documents`, whose properties are `written`: every check
/// of an altered machine's states over its one graph, and each of its
/// temporal properties by a run of its own, as of the machine, each run read
/// from `stored` where it is given and holds it.
fn judge_coverage(
    documents: &Documents,
    written: &PropertiesModule,
    verdicts: &[PropertyVerdict],
    tools: tlc::Tools<'_>,
    resources: tlc::Resources,
    stored: Option<&RunStore>,
) -> Result<Coverage, FormalError> {
    let held: Vec<&Guarantee> = written
        .guarantees
        .iter()
        .chain(&written.invariants)
        .filter(|guarantee| {
            verdicts
                .iter()
                .any(|verdict| verdict.req == guarantee.req && verdict.verdict.holds())
        })
        .collect();
    let mut alterations = Vec::new();
    let made = coverage::alterations(&documents.machine.model);
    let count = made.len();
    for (at, alteration) in made.into_iter().enumerate() {
        let described = alteration.describe();
        let _step = super::progress::step(format!("alteration {} of {count}, {described}", at + 1));
        let altered_documents = Documents {
            machine: super::properties::Read {
                path: documents.machine.path.clone(),
                text: documents.machine.text.clone(),
                model: alteration.apply(&documents.machine.model),
            },
            properties: documents.properties.clone(),
            observers: documents.observers.clone(),
            promise: documents.promise.clone(),
            exploration: documents.exploration.clone(),
            deployed_as: documents.deployed_as.clone(),
            children: documents.children.clone(),
        };
        let altered = match super::properties::write(&altered_documents) {
            Ok(altered) => altered,
            Err(refused) => {
                alterations.push(AlterationVerdict {
                    alteration: described,
                    noticed_by: Vec::new(),
                    not_judged: Some(format!("the altered machine has no model: {refused}")),
                });
                continue;
            }
        };
        let stage = WorkDir::new("coverage")?;
        stage_modules(stage.path(), &altered)?;
        let runner = Runner {
            tools,
            sources: stage.path(),
            written: &altered,
            resources,
            stored,
        };
        // The altered module states each guarantee by the operator the
        // machine's own does: they are written from the same properties.
        let mut states = Vec::new();
        let mut properties = Vec::new();
        let bound_checks = BoundChecks::planned(&altered, &mut states);
        let own: Vec<(Option<usize>, Option<usize>)> = held
            .iter()
            .map(|guarantee| match guarantee.judged {
                Judged::Invariant => (
                    Some(push(&mut states, StateCheck::every(&guarantee.operator))),
                    None,
                ),
                Judged::Possible => (
                    Some(push(
                        &mut states,
                        StateCheck {
                            from: guarantee.from.as_deref(),
                            ..StateCheck::possible(&guarantee.operator)
                        },
                    )),
                    None,
                ),
                Judged::Temporal => (
                    None,
                    Some(push(&mut properties, guarantee.operator.as_str())),
                ),
                Judged::Refinement | Judged::Noninterference => (None, None),
            })
            .collect();
        let found_states = runner.states(&states)?;
        let found = runner.apart(&properties)?;
        let holding = runner.bounds_of(&bound_checks, &found_states).holding;
        let mut noticed_by = Vec::new();
        let mut not_judged = None;
        for (place, guarantee) in held.iter().enumerate() {
            let verdict = match own[place] {
                (Some(at), _) => state_verdict(&found_states[at], guarantee.judged, &holding),
                (None, Some(at)) => verdict_of(&found[at], &holding),
                (None, None) => {
                    runner
                        .alone(
                            guarantee.judged,
                            &guarantee.operator,
                            guarantee.from.as_deref(),
                            &holding,
                            false,
                        )?
                        .0
                }
            };
            match verdict {
                Verdict::Violated { .. } => noticed_by.push(guarantee.req.clone()),
                Verdict::NotJudged { why } if not_judged.is_none() => {
                    not_judged = Some(format!("`{}`: {why}", guarantee.req));
                }
                _ => {}
            }
        }
        alterations.push(AlterationVerdict {
            alteration: described,
            noticed_by,
            not_judged,
        });
    }
    Ok(Coverage { alterations })
}

/// What a run of a formal judge reads beside the modules the judge carries
/// and stages into every run (`super::stage_modules`) and the pinned TLC and
/// Java: each module staged for it, by its name and its text, and whether
/// TLC is given the pinned Apalache's standard modules, as it is where a
/// module the run reads extends one. A judge stages and admits by it, and
/// keys what it judges by it, so no run reads what its key leaves out: the
/// properties judge, which keys the obligation of an invariant it discharges
/// by it (`super::obligations`), and the judge of a models manifest, which
/// keys each unit by it (`super::units`, docs/adr/0226).
pub(super) struct Reads<'a> {
    /// The modules a run reads beside those the judge carries: of the
    /// properties judge, [`PropertiesModule::modules`]; of a unit of a
    /// models manifest, those its modules read beside the manifest or bring
    /// by its imports.
    pub(super) modules: Vec<(String, &'a str)>,
    pub(super) apalache: bool,
}

impl<'a> Reads<'a> {
    /// What a run staged with `modules` reads, where a module the judge
    /// carries that it reads extends a standard module of Apalache's when
    /// `carried_extend_apalache`: TLC is given Apalache's where that one or
    /// a module of `modules` extends one.
    pub(super) fn of(modules: Vec<(String, &'a str)>, carried_extend_apalache: bool) -> Self {
        let apalache = carried_extend_apalache
            || modules
                .iter()
                .any(|(_, text)| super::models::extends_apalache(text));
        Self { modules, apalache }
    }

    /// Write each module the run is staged with into `dir`, where it reads
    /// them beside the modules the judge carries.
    pub(super) fn stage(&self, dir: &Path) -> Result<(), FormalError> {
        for (module, text) in &self.modules {
            stage_module(dir, module, text)?;
        }
        Ok(())
    }
}

/// What every run of the properties judge over `written` reads ([`Reads`]):
/// the modules it writes, and the semantics, which each reads.
pub(super) fn reads(written: &PropertiesModule) -> Reads<'_> {
    Reads::of(written.modules(), semantics_extend_apalache())
}

/// The configurations of the runs that decide the invariant `operator` of
/// the machine's own state over `written` (docs/adr/0115, D15 and D16), by
/// the name the key of its obligation gives each: the graph of the reachable
/// states every check of the states is decided over (`config:graph`), and
/// the run of the safe specification that checks it alone, for the
/// behaviour TLC gives of a violation (`config`). Each carries the
/// capacities of the machine's queues and whether arrivals wait for it to
/// settle, so the key of the obligation is of each.
pub(super) fn invariant_configs(
    written: &PropertiesModule,
    operator: &str,
) -> [(&'static str, String); 2] {
    [
        (
            "config:graph",
            written.config(Spec::Possible, Check::Nothing),
        ),
        (
            "config",
            written.config(Spec::Safe, Check::Invariant(operator)),
        ),
    ]
}

/// Write each module every run over `written` reads ([`reads`]) into `dir`,
/// where every run reads them beside the semantics each run is staged with
/// (`super::stage_modules`).
pub(super) fn stage_modules(dir: &Path, written: &PropertiesModule) -> Result<(), FormalError> {
    reads(written).stage(dir)
}

/// Write the module `module`, whose text is `text`, into `dir`, where a run
/// reads it.
fn stage_module(dir: &Path, module: &str, text: &str) -> Result<(), FormalError> {
    stage_file(dir, &format!("{module}.tla"), text)
}

/// Write the file `file`, whose text is `text`, into `dir`, where a run
/// reads it.
pub(super) fn stage_file(dir: &Path, file: &str, text: &str) -> Result<(), FormalError> {
    let path = dir.join(file);
    std::fs::write(&path, text).map_err(|e| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!("cannot write {}: {e}", path.display()),
    })
}

/// The runs of one judgement, over the modules staged once, each staged with
/// the properties module as it reads it
/// ([`PropertiesModule::text_read_by`]) and read from `stored`, the store
/// of runs, where it is given and holds the run (docs/adr/0230).
pub(super) struct Runner<'a> {
    pub(super) tools: tlc::Tools<'a>,
    pub(super) sources: &'a Path,
    pub(super) written: &'a PropertiesModule,
    pub(super) resources: tlc::Resources,
    pub(super) stored: Option<&'a RunStore>,
}

/// Why a check that was never asked is not judged.
const UNASKED: &str =
    "no run asked it: it is asked only while the guarantee it makes stronger holds";

/// Why a check of the behaviours was not answered: the run that made it
/// alone answered neither of TLC's verdicts, its status and what it printed
/// read as [`not_answered`] reads them, `what` what it was to decide; or it
/// was not asked.
fn unanswered(found: &Outcome, what: &str) -> String {
    match found {
        Outcome::Unanswered(answer) | Outcome::Broken(answer) => {
            not_answered(what, answer.status, &answer.output)
        }
        Outcome::Holds | Outcome::Unasked => UNASKED.to_string(),
    }
}

/// What `found` says of a temporal property, as [`classify`] reads the run
/// made of it alone ([`together::apart`]); `holding` is what a run that
/// holds is said to show.
fn verdict_of(found: &Outcome, holding: &Verdict) -> Verdict {
    match found {
        Outcome::Holds => holding.clone(),
        Outcome::Broken(answer) | Outcome::Unanswered(answer) => {
            classify(answer, tlc::LIVENESS, holding)
        }
        Outcome::Unasked => Verdict::NotJudged {
            why: UNASKED.to_string(),
        },
    }
}

/// The head of TLC's account of what `found` broke, `what` by the names the
/// run checked it by and its document gives it: the run that broke it
/// ([`super::progress::violation_head`]); none where none did.
fn broken_head(found: &Outcome, what: &str) -> Option<String> {
    match found {
        Outcome::Broken(answer) => Some(super::progress::violation_head(answer.run, what)),
        Outcome::Holds | Outcome::Unanswered(_) | Outcome::Unasked => None,
    }
}

/// The runs of TLC a judgement of one machine makes, by what each decides:
/// [`Runner`] makes them, over the modules it staged, and a test of the
/// plan of a judgement ([`search`]) counts them.
trait Searches {
    /// What `over` asks of each of `predicates`, decided over the one graph
    /// of the module that carries them all, in order; or why the graph was
    /// not read.
    fn graph(
        &self,
        predicates: &[&str],
        over: &[Over],
    ) -> Result<Result<Vec<bool>, String>, FormalError>;

    /// One run of the safe specification checking `invariants` together.
    fn invariants(&self, invariants: &[&str]) -> Result<tlc::Answer, FormalError>;

    /// One run of the live specification checking the temporal property
    /// `property` alone.
    fn property(&self, property: &str) -> Result<tlc::Answer, FormalError>;

    /// The same searches, each made with an equal share of what the judge
    /// was given, where `at_once` of them are made at the same time
    /// ([`tlc::Resources::shared`]).
    fn shared(&self, at_once: NonZeroUsize) -> Self
    where
        Self: Sized;
}

/// What the searches of one judgement found: each check of the states, in
/// the order it was asked, and each temporal property, in the order it was
/// asked.
struct Searched {
    states: Vec<Found>,
    found: Vec<Outcome>,
}

/// One search a judgement plans, which reads nothing another search of it
/// finds: the one graph of its states, or one temporal property alone.
#[derive(Debug, Clone, Copy)]
enum Search<'q> {
    States,
    Property(&'q str),
}

impl Search<'_> {
    /// How the line of a search that could not be made names it.
    fn named(self) -> String {
        match self {
            Search::States => "the graph of the states".to_string(),
            Search::Property(property) => format!("the temporal property {property}"),
        }
    }
}

/// What one search found.
enum Made {
    States(Vec<Found>),
    Property(Outcome),
}

/// What opens the line of a search that could not be made.
const UNMADE_LINE: &str = "not made";

/// A search that could not be made: a run it needed did not run, or ran out
/// of what it was given, which is no verdict of any check. No search
/// planned with it is read: none starts after it, and each made at the same
/// time is ended ([`made_at_once`]).
#[derive(Debug)]
struct Unmade {
    search: String,
    error: FormalError,
}

impl Unmade {
    /// Say in `report` which search could not be made, and give what it
    /// failed with, the judgement's failure.
    fn said(self, report: &mut Report<'_>) -> FormalError {
        (report.out)(&format!(
            "{UNMADE_LINE}: {}; no search planned with it is judged",
            self.search
        ));
        self.error
    }
}

/// Every check of `states` and `properties` made by `searches`
/// (docs/adr/0115, D15, "One search for many checks", "Each progress check
/// a search of its own" and "Searches made at once"): every check of the
/// states over the one graph of one run, which no check broken ends
/// ([`states_by`]), and each temporal property by a run of its own
/// ([`together::of_property`]). A temporal property broken answers itself
/// alone: no check of the states is searched again for it, and no other
/// property's run is left out or made with it.
///
/// The searches read nothing of each other, so `at_once` of them are made
/// at the same time, never more than are planned, each given an equal share
/// of what the judge was given ([`Searches::shared`]); one at a time, each
/// is given the whole. What each found is kept at its place in the plan, so
/// what is said of it, and in what order, is the same whatever order the
/// searches end in. A search that cannot be made is the answer, and no other
/// is read ([`Unmade`]).
fn search<'q, S: Searches + Sync>(
    states: &[StateCheck<'q>],
    properties: &[&'q str],
    searches: &S,
    at_once: NonZeroUsize,
) -> Result<Searched, Unmade> {
    let mut planned = Vec::with_capacity(1 + properties.len());
    if !states.is_empty() {
        planned.push(Search::States);
    }
    planned.extend(
        properties
            .iter()
            .map(|&property| Search::Property(property)),
    );
    let at_once = at_once.min(NonZeroUsize::new(planned.len()).unwrap_or(NonZeroUsize::MIN));
    let shared;
    let searching = if at_once.get() > 1 {
        shared = searches.shared(at_once);
        &shared
    } else {
        searches
    };
    let made = made_at_once(&planned, at_once, |search| match *search {
        Search::States => states_by(states, searching).map(Made::States),
        Search::Property(property) => searching
            .property(property)
            .map(|answer| Made::Property(together::of_property(answer))),
    })
    .map_err(|(at, error)| Unmade {
        search: planned[at].named(),
        error,
    })?;
    let mut searched = Searched {
        states: Vec::new(),
        found: Vec::with_capacity(properties.len()),
    };
    for made in made {
        match made {
            Made::States(found) => searched.states = found,
            Made::Property(outcome) => searched.found.push(outcome),
        }
    }
    Ok(searched)
}

/// `make` of each of `planned`, `at_once` of them at a time, each on a
/// thread of its own that takes the next in the order of `planned`, in
/// the steps of the judgement on this thread ([`super::progress::steps_here`]):
/// what each made, at its place in `planned`, whatever order they end in.
/// The first that fails is the answer, by its place, and ends the others: no
/// make starts after it, and every tool a make started at the same time is
/// ended with its group ([`super::ending::Halt`]), so what they would have
/// made is never read. One at a time, each is made on this thread, in order,
/// and none after the first that fails.
fn made_at_once<I: Sync, T: Send, E: Send>(
    planned: &[I],
    at_once: NonZeroUsize,
    make: impl Fn(&I) -> Result<T, E> + Sync,
) -> Result<Vec<T>, (usize, E)> {
    let at_once = at_once.get().min(planned.len());
    if at_once <= 1 {
        return planned
            .iter()
            .enumerate()
            .map(|(at, item)| make(item).map_err(|error| (at, error)))
            .collect();
    }
    let halt = Arc::new(super::ending::Halt::default());
    let next = AtomicUsize::new(0);
    let made: Mutex<Vec<Option<T>>> = Mutex::new(planned.iter().map(|_| None).collect());
    let failed: Mutex<Option<(usize, E)>> = Mutex::new(None);
    let steps = super::progress::steps_here();
    std::thread::scope(|scope| {
        for _ in 0..at_once {
            crate::stack::spawn_scoped(scope, || {
                let _steps: Vec<super::progress::Step> =
                    steps.iter().cloned().map(super::progress::step).collect();
                super::ending::Halt::within(&halt, || {
                    while !halt.halted() {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = planned.get(at) else {
                            break;
                        };
                        match make(item) {
                            Ok(answer) => locked(&made)[at] = Some(answer),
                            Err(error) => {
                                let mut first = locked(&failed);
                                if first.is_none() {
                                    *first = Some((at, error));
                                }
                                drop(first);
                                halt.halt();
                            }
                        }
                    }
                });
            });
        }
    });
    if let Some(failed) = failed.into_inner().unwrap_or_else(PoisonError::into_inner) {
        return Err(failed);
    }
    Ok(made
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .into_iter()
        .map(|made| made.expect("every search planned is made where none failed"))
        .collect())
}

/// What `mutex` holds, whether or not a thread that held it panicked.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every one of `checks` of the states the search reaches, over the one
/// graph of a run whose states carry each, made by `searches`; where that
/// graph is not read, by the runs of a judge with none ([`states::decide`]).
fn states_by(
    checks: &[StateCheck<'_>],
    searches: &impl Searches,
) -> Result<Vec<Found>, FormalError> {
    states::decide(
        checks,
        |names, over| searches.graph(names, over),
        |invariants| searches.invariants(invariants),
        |name, from| possible_by(searches, name, from),
    )
}

/// `AG EF` of `name`, from the condition `from` where it is asked from
/// one, over a graph of its own made by `searches` ([`states::asked`]).
fn possible_by(
    searches: &impl Searches,
    name: &str,
    from: Option<&str>,
) -> Result<Result<bool, String>, FormalError> {
    let (names, over) = states::asked(&[StateCheck {
        from,
        ..StateCheck::possible(name)
    }]);
    Ok(searches.graph(&names, &over)?.map(|each| each[0]))
}

impl Searches for Runner<'_> {
    /// It is never made where the machine's model writes a literal TLC
    /// cannot hold, refused as a run of the properties module is
    /// ([`beyond_tlc`]).
    fn graph(
        &self,
        predicates: &[&str],
        over: &[Over],
    ) -> Result<Result<Vec<bool>, String>, FormalError> {
        if let Some(refused) = beyond_tlc(&self.written.module, &self.written.machine) {
            return Err(refused);
        }
        let (name, text) = self.written.carrying_module(predicates);
        let _step = super::progress::step(together::step_of_names(predicates));
        let config = self.written.config(Spec::Possible, Check::Nothing);
        let beside = [self.properties_read_by(&config, &[(format!("{name}.tla"), text.clone())])?];
        super::models::decided_over_graph(
            self.stored,
            &Carrying {
                tools: self.tools,
                sources: self.sources,
                carried: (name.as_str(), text.as_str()),
                beside: &beside,
                config_text: &config,
                resources: self.resources,
            },
            over,
        )
    }

    fn invariants(&self, invariants: &[&str]) -> Result<tlc::Answer, FormalError> {
        let _step = super::progress::step(together::step_of_names(invariants));
        self.run(Spec::Safe, Check::Invariants(invariants))
    }

    fn property(&self, property: &str) -> Result<tlc::Answer, FormalError> {
        let _step = super::progress::step(together::step_alone(property));
        self.run(Spec::Live, Check::Property(property))
    }

    fn shared(&self, at_once: NonZeroUsize) -> Self {
        Runner {
            tools: self.tools,
            sources: self.sources,
            written: self.written,
            resources: self.resources.shared(at_once),
            stored: self.stored,
        }
    }
}

impl Runner<'_> {
    /// The properties module as a run of this judgement whose configuration
    /// is `config` and that is written `beside` is staged with it, by the
    /// name of its file: with the definitions the files it reads beside it
    /// name ([`PropertiesModule::text_read_by`]), the modules staged in
    /// `sources`, those the judge carries, `beside` and `config` among them.
    /// It is written over the module of the same name in `sources`.
    fn properties_read_by(
        &self,
        config: &str,
        beside: &[(String, String)],
    ) -> Result<(String, String), FormalError> {
        let file = format!("{}.tla", self.written.module);
        let staged = super::staged_files(self.sources, beside, Reader::Checker)?;
        let texts: Vec<String> = staged
            .iter()
            .filter(|(name, _)| name.as_os_str() != std::ffi::OsStr::new(&file))
            .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
            .collect();
        let mut read: Vec<&str> = texts.iter().map(String::as_str).collect();
        read.push(config);
        let text = self.written.text_read_by(&read);
        Ok((file, text))
    }

    /// Every one of `checks` of the states the search reaches, over the one
    /// graph of a run whose states carry each ([`states_by`]).
    fn states(&self, checks: &[StateCheck<'_>]) -> Result<Vec<Found>, FormalError> {
        states_by(checks, self)
    }

    /// `AG EF` of `name`, from the condition `from` where it is asked from
    /// one, over a graph of its own ([`possible_by`]).
    fn possible(
        &self,
        name: &str,
        from: Option<&str>,
    ) -> Result<Result<bool, String>, FormalError> {
        possible_by(self, name, from)
    }

    /// Every invariant of `plan` made by as few runs of the safe
    /// specification as TLC's answers allow ([`together::settle`]).
    fn settle(&self, plan: &[Planned<'_>]) -> Result<Vec<Outcome>, FormalError> {
        together::settle(plan, |invariants| self.invariants(invariants))
    }

    /// Each of `properties` made by a run of the live specification of its
    /// own ([`together::apart`]).
    fn apart(&self, properties: &[&str]) -> Result<Vec<Outcome>, FormalError> {
        together::apart(properties, |property| self.property(property))
    }

    /// What `found` says of a temporal property, with the scenario of a
    /// violation ([`verdict_of`], [`with_scenario`]).
    fn said(&self, found: &Outcome, holding: &Verdict) -> Verdict {
        let verdict = verdict_of(found, holding);
        match found {
            Outcome::Broken(answer) => self.read_scenario(verdict, &answer.output),
            Outcome::Holds | Outcome::Unanswered(_) | Outcome::Unasked => verdict,
        }
    }

    /// What `guarantee`'s own check says of it, `checks` where its checks
    /// are, `states` and `found` what the checks of the states and of the
    /// behaviours found, and `holding` what one that holds is said to show,
    /// with the head of TLC's account of a violation. An invariant the graph
    /// found broken is run alone, for the behaviour TLC gives of it; a
    /// refinement is judged by a run of its own.
    fn guarantee(
        &self,
        guarantee: &Guarantee,
        checks: &GuaranteeChecks,
        states: &[Found],
        found: &[Outcome],
        holding: &Verdict,
    ) -> Result<(Verdict, Option<String>), FormalError> {
        let what = format!("{} ({})", guarantee.operator, guarantee.req);
        let broken =
            |run: Option<usize>| run.map(|run| super::progress::violation_head(run, &what));
        if let Some(at) = checks.state {
            if guarantee.judged == Judged::Invariant && states[at].held("the property") == Ok(false)
            {
                let (verdict, run) = self.alone(
                    guarantee.judged,
                    &guarantee.operator,
                    guarantee.from.as_deref(),
                    holding,
                    true,
                )?;
                return Ok((verdict, broken(run)));
            }
            return Ok((state_verdict(&states[at], guarantee.judged, holding), None));
        }
        if let Some(at) = checks.property {
            return Ok((
                self.said(&found[at], holding),
                broken_head(&found[at], &what),
            ));
        }
        let (verdict, run) = self.alone(
            guarantee.judged,
            &guarantee.operator,
            guarantee.from.as_deref(),
            holding,
            true,
        )?;
        Ok((verdict, broken(run)))
    }

    /// The witness of each of `guarantees` that is a `<sce:possible>` whose
    /// verdict, in `said`, holds: the run TLC finds from the start to a state
    /// where it holds, by breaking the invariant that it never holds; or why
    /// there is none. None for every other guarantee. The witnesses are
    /// found by as few runs as TLC's answers allow, each ended at the first
    /// state that breaks one.
    fn witnesses(
        &self,
        guarantees: &[&Guarantee],
        said: &[(Verdict, Option<String>)],
    ) -> Result<Vec<Option<Result<RunTrace, String>>>, FormalError> {
        let mut plan = Vec::new();
        let placed: Vec<Option<usize>> = guarantees
            .iter()
            .zip(said)
            .map(|(guarantee, (verdict, _))| match &guarantee.witness {
                Some(unseen) if verdict.holds() => {
                    Some(push(&mut plan, Planned::invariant(unseen)))
                }
                _ => None,
            })
            .collect();
        let found = self.settle(&plan)?;
        Ok(placed
            .into_iter()
            .map(|place| place.map(|at| self.witness_of(&found[at])))
            .collect())
    }

    /// What a run that holds is said to show, and, where the environment
    /// waits for the machine to settle, whether no step passes a capacity the
    /// document declares (docs/adr/0115, D15), decided over the one graph of
    /// the bounds' checks.
    pub(super) fn bounds(&self) -> Result<(Verdict, Option<Verdict>), FormalError> {
        let mut states = Vec::new();
        let checks = BoundChecks::planned(self.written, &mut states);
        let found = self.states(&states)?;
        let bounds = self.bounds_of(&checks, &found);
        let kept = self.capacities(&bounds)?.map(|(verdict, _)| verdict);
        Ok((bounds.holding, kept))
    }

    /// What the bounds' `checks` say, `found` what the checks of the states
    /// found. There no count of arrivals bounds the search where the
    /// environment waits for the machine to settle, and each queue's capacity
    /// does: one the document declares is a violation where a step would pass
    /// it, since the runtime refuses that step, and is a bound the search
    /// reached besides, since the model does not take the step; one it does
    /// not declare is a bound reached alone. Either way TLC's integer range
    /// is a bound of its own where a step can be withheld at it, and so is a
    /// hand-off to a child withheld, and the sets of values the exploration
    /// names are bounds every run is within.
    fn bounds_of(&self, checks: &BoundChecks, found: &[Found]) -> Bounds {
        let range = match checks
            .integer_range
            .map(|at| found[at].held("whether a step was withheld at TLC's integers"))
        {
            None => Ok(false),
            Some(within) => within.map(|within| !within),
        };
        // docs/adr/0214, the amendment of 2026-12-09, S25.
        let handed = match checks
            .hand_offs
            .map(|at| found[at].held("whether a hand-off to a child was withheld"))
        {
            None => Ok(false),
            Some(within) => within.map(|within| !within),
        };
        let named = &self.written.machine.tables.bounds;
        if !self.written.arrives_settled {
            let holding = match checks
                .within_most
                .map(|at| found[at].held("whether the most events were reached"))
            {
                None | Some(Ok(true)) => Verdict::HoldsOfTheWholeSpace,
                Some(Ok(false)) => Verdict::HoldsWithin {
                    bounds: vec![format!(
                        "the most events from outside ({})",
                        self.written.most
                    )],
                },
                Some(Err(why)) => Verdict::NotJudged { why },
            };
            let holding = checks
                .children
                .iter()
                .fold(holding, |holding, (at, bound)| {
                    match found[*at].held("whether the most events to a child were reached") {
                        Ok(true) => holding,
                        Ok(false) => within_named(holding, std::slice::from_ref(bound)),
                        Err(why) => Verdict::NotJudged { why },
                    }
                });
            // docs/adr/0214, D16: a guarantee of the order of sends is read
            // where no count it compares is held, and a search that reached
            // the hold judged nothing past it.
            let holding = match checks.sent_counts.map(|at| {
                found[at].held("whether a count an order of sends compares reached the hold")
            }) {
                None | Some(Ok(true)) => holding,
                Some(Ok(false)) => within_named(holding, &[order_hold(self.written.most)]),
                Some(Err(why)) => Verdict::NotJudged { why },
            };
            let holding = within_integer_range(within_named(holding, named), range);
            return Bounds {
                holding: within_bound(holding, handed, HAND_OFF_BOUND),
                passed: None,
                declared: false,
            };
        }
        let mut reached = Vec::new();
        let mut unanswered_at = None;
        let mut passed = None;
        for (capacity, &at) in self.written.capacities.iter().zip(&checks.capacities) {
            let what = format!("whether a step passes {}", capacity.bound());
            match found[at].held(&what) {
                Ok(true) => {}
                Ok(false) => {
                    reached.push(capacity.bound());
                    if capacity.declared && passed.is_none() {
                        passed = Some(capacity.queue.invariant());
                    }
                }
                Err(why) => {
                    if unanswered_at.is_none() {
                        unanswered_at = Some(Verdict::NotJudged { why });
                    }
                }
            }
        }
        let holding = match unanswered_at {
            Some(not_judged) => not_judged,
            None if reached.is_empty() => Verdict::HoldsOfTheWholeSpace,
            None => Verdict::HoldsWithin { bounds: reached },
        };
        let holding = within_integer_range(within_named(holding, named), range);
        Bounds {
            holding: within_bound(holding, handed, HAND_OFF_BOUND),
            passed,
            declared: self
                .written
                .capacities
                .iter()
                .any(|capacity| capacity.declared),
        }
    }

    /// Whether every queue keeps within the capacity the document declares,
    /// where it declares one, as `bounds` found, with the head of TLC's
    /// account of a step that passes one: that run, made alone of the
    /// capacity passed, for the behaviour TLC gives of it.
    fn capacities(
        &self,
        bounds: &Bounds,
    ) -> Result<Option<(Verdict, Option<String>)>, FormalError> {
        if !bounds.declared {
            return Ok(None);
        }
        let Some(passed) = bounds.passed else {
            return Ok(Some((bounds.holding.clone(), None)));
        };
        let answer = self.run(Spec::Safe, Check::Invariant(passed))?;
        if answer.status != tlc::SAFETY {
            return Ok(Some((
                Verdict::NotJudged {
                    why: not_answered(
                        &format!("the run of a step that passes {passed}"),
                        answer.status,
                        &answer.output,
                    ),
                },
                None,
            )));
        }
        let verdict = self.read_scenario(
            Verdict::Violated {
                run: account(&answer.output),
                scenario: None,
            },
            &answer.output,
        );
        let head = super::progress::violation_head(answer.run, passed);
        Ok(Some((verdict, Some(head))))
    }

    /// The witness of a `<sce:possible>` that holds, `found` what the runs
    /// answered of the invariant that its condition never holds: the run TLC
    /// found to break it; or why there is none.
    fn witness_of(&self, found: &Outcome) -> Result<RunTrace, String> {
        match found {
            Outcome::Broken(answer) => scenario_of(
                &answer.output,
                &self.written.rows,
                &self.written.machine.tables,
                &self.written.children,
            )
            .map_err(|why| {
                format!(
                    "the run TLC found to a state where it holds is not read as a scenario \
                     every lane replays: {why}"
                )
            }),
            Outcome::Holds => Err(
                "it is possible from every reachable state, and no run from the start reaches \
                 a state where it holds, which cannot both be"
                    .to_string(),
            ),
            other => Err(unanswered(other, "a run to a state where it holds")),
        }
    }

    /// `verdict` with the scenario of the run TLC gave in `output`
    /// ([`with_scenario`]).
    fn read_scenario(&self, verdict: Verdict, output: &str) -> Verdict {
        with_scenario(
            verdict,
            output,
            &self.written.rows,
            &self.written.machine.tables,
            &self.written.children,
        )
    }

    /// One run of `spec` checking `check`, refused where it passed a
    /// queue's capacity ([`overflowed`]).
    fn run(&self, spec: Spec, check: Check<'_>) -> Result<tlc::Answer, FormalError> {
        self.run_module(&self.written.module, spec, check)
    }

    /// One run of `spec` checking `check` over `module`, a module staged
    /// beside the properties module that extends it, refused where it passed
    /// a queue's capacity ([`overflowed`]), and never made where the
    /// machine's model writes a literal TLC cannot hold ([`beyond_tlc`]).
    pub(super) fn run_module(
        &self,
        module: &str,
        spec: Spec,
        check: Check<'_>,
    ) -> Result<tlc::Answer, FormalError> {
        if let Some(refused) = beyond_tlc(module, &self.written.machine) {
            return Err(refused);
        }
        let config_name = format!("{module}.cfg");
        let config_text = self.written.config(spec, check);
        let extra = [self.properties_read_by(&config_text, &[])?];
        let answer = run_store::answer(
            self.stored,
            &tlc::Run {
                tools: self.tools,
                sources: self.sources,
                module,
                config_name: &config_name,
                config_text: &config_text,
                extra: &extra,
                resources: self.resources,
                graph: tlc::Graph::Unasked,
            },
        )?;
        match overflowed(module, &answer) {
            Some(refused) => Err(refused),
            None => Ok(answer),
        }
    }

    /// One run of the self-composition checking `invariant`, the invariant
    /// of a statement of two runs (docs/adr/0151, D7 and D10), over the
    /// module of its environment; refused where either copy passed a queue's
    /// capacity, as [`Runner::run_module`] refuses one, and never made where
    /// the properties state no such statement.
    fn run_composed(&self, invariant: &str) -> Result<tlc::Answer, FormalError> {
        let Some(composed) = &self.written.composed else {
            return Err(FormalError::ToolUnavailable {
                tool: "TLC".to_string(),
                detail: format!(
                    "{invariant} is the invariant of a statement of two runs, and the \
                     properties module holds no self-composition to check it on"
                ),
            });
        };
        let module = composed.environment.as_str();
        if let Some(refused) = beyond_tlc(module, &self.written.machine) {
            return Err(refused);
        }
        let config_name = format!("{module}.cfg");
        let config_text = self.written.composed_config(invariant);
        let extra = [self.properties_read_by(&config_text, &[])?];
        let answer = run_store::answer(
            self.stored,
            &tlc::Run {
                tools: self.tools,
                sources: self.sources,
                module,
                config_name: &config_name,
                config_text: &config_text,
                extra: &extra,
                resources: self.resources,
                graph: tlc::Graph::Unasked,
            },
        )?;
        match overflowed_past(module, &answer, &[super::self_composed::NO_OVERFLOW]) {
            Some(refused) => Err(refused),
            None => Ok(answer),
        }
    }

    /// What a run of its own says of `operator`, judged as `judged`, with
    /// the scenario of a violation where `scenario` is asked, and the number
    /// of the run that found the violation it says, where it says one: a
    /// refinement, judged under a specification of its own, and a part of a
    /// temporal guarantee made stronger, which TLC would not name broken
    /// among others. A possibility is asked from `from` where it names a
    /// condition.
    fn alone(
        &self,
        judged: Judged,
        operator: &str,
        from: Option<&str>,
        holding: &Verdict,
        scenario: bool,
    ) -> Result<(Verdict, Option<usize>), FormalError> {
        let (answer, violated) = match judged {
            Judged::Invariant => (
                self.run(Spec::Safe, Check::Invariant(operator))?,
                tlc::SAFETY,
            ),
            Judged::Temporal => (
                self.run(Spec::Live, Check::Property(operator))?,
                tlc::LIVENESS,
            ),
            Judged::Refinement => {
                // docs/adr/0156, D6: a refinement is a safety part and a
                // liveness part, and TLC ends a run that breaks the first
                // with its safety status and one that breaks the second with
                // its liveness status; either is a violation.
                let answer = self.run(Spec::Refine, Check::Property(operator))?;
                let violated = if answer.status == tlc::SAFETY {
                    tlc::SAFETY
                } else {
                    tlc::LIVENESS
                };
                (answer, violated)
            }
            // docs/adr/0151, D7 and D10: an invariant of the self-composition,
            // whose violation is TLC's account of a pair of runs: no lane
            // replays two runs as one, so it has no scenario.
            Judged::Noninterference => {
                let answer = self.run_composed(operator)?;
                let verdict = classify(&answer, tlc::SAFETY, holding);
                let run = matches!(verdict, Verdict::Violated { .. }).then_some(answer.run);
                return Ok((verdict, run));
            }
            Judged::Possible => {
                let decided = self.possible(operator, from)?;
                return Ok((possible_verdict(decided, holding), None));
            }
        };
        let verdict = classify(&answer, violated, holding);
        let verdict = if scenario {
            self.read_scenario(verdict, &answer.output)
        } else {
            verdict
        };
        let run = matches!(verdict, Verdict::Violated { .. }).then_some(answer.run);
        Ok((verdict, run))
    }
}

/// The bound a search that reached the hold of a count a guarantee of the
/// order of sends compares is named by, the most events that come being
/// `most` (docs/adr/0214, D16).
fn order_hold(most: u32) -> String {
    format!("the most sends of an event an order of sends counts ({most})")
}

/// `holding` within the sets of values the exploration names that are not
/// every value of their kind (`named`): every run chooses from each, so a
/// verdict that holds holds within them (docs/adr/0115, D15, "A bound is not
/// an assumption").
fn within_named(holding: Verdict, named: &[String]) -> Verdict {
    if named.is_empty() {
        return holding;
    }
    match holding {
        Verdict::HoldsOfTheWholeSpace => Verdict::HoldsWithin {
            bounds: named.to_vec(),
        },
        Verdict::HoldsWithin { mut bounds } => {
            bounds.extend(named.iter().cloned());
            Verdict::HoldsWithin { bounds }
        }
        other => other,
    }
}

/// What a run that holds is said to show, `holding`, once the search's reach
/// of TLC's integers is read (`range`, a run of [`WITHIN_INTEGER_RANGE`];
/// docs/adr/0156, D17): [`INTEGER_RANGE`] is named beside the bounds already
/// reached where a step was withheld there, and nothing is judged where
/// whether one was is not known, unless nothing was judged already.
fn within_integer_range(holding: Verdict, range: Result<bool, String>) -> Verdict {
    within_bound(holding, range, INTEGER_RANGE)
}

/// What a run that holds is said to show, `holding`, once whether the
/// search reached `bound` is read (`reached`): the bound is named beside
/// those already reached where it was, and nothing is judged where whether it
/// was is not known, unless nothing was judged already.
fn within_bound(holding: Verdict, reached: Result<bool, String>, bound: &str) -> Verdict {
    match reached {
        Ok(false) => holding,
        Ok(true) => match holding {
            Verdict::HoldsOfTheWholeSpace => Verdict::HoldsWithin {
                bounds: vec![bound.to_string()],
            },
            Verdict::HoldsWithin { mut bounds } => {
                bounds.push(bound.to_string());
                Verdict::HoldsWithin { bounds }
            }
            other => other,
        },
        Err(why) => {
            if matches!(holding, Verdict::NotJudged { .. }) {
                holding
            } else {
                Verdict::NotJudged { why }
            }
        }
    }
}

/// Why no run of TLC is made over `module`, which extends `machine`'s model:
/// the model writes integer literals past a signed 32-bit integer's range,
/// which TLC refuses where it reads a module, each named; Apalache, whose
/// integers have no bound, is the route to a verdict on them
/// (docs/adr/0156, D17). The model itself is not refused. None where it
/// writes no such literal.
fn beyond_tlc(module: &str, machine: &DocumentModel) -> Option<FormalError> {
    let literals = &machine.tables.past_tlc;
    (!literals.is_empty()).then(|| FormalError::ToolUnavailable {
        tool: "TLC".to_string(),
        detail: format!(
            "{module} extends the model {}, which writes {}, past the integers TLC holds \
             ({} to {}): TLC refuses such a numeral where it reads a module, so no run of \
             TLC judges it, and Apalache, whose integers have no bound, is the route to a \
             verdict on it",
            machine.module,
            literals
                .iter()
                .map(|literal| format!("the literal {literal}"))
                .collect::<Vec<_>>()
                .join(", "),
            i32::MIN,
            i32::MAX
        ),
    })
}

/// `verdict` with the scenario of the run TLC gave in `output`, where it is
/// a violation: one whose behaviour cannot be read as a scenario is not
/// judged, since no lane could replay it. `rows`, `tables` and `children` are
/// the machine's, as [`scenario_of`] reads them.
fn with_scenario(
    verdict: Verdict,
    output: &str,
    rows: &[Option<Fired>],
    tables: &ModelTables,
    children: &[ChildModel],
) -> Verdict {
    match verdict {
        Verdict::Violated {
            run,
            scenario: None,
        } => match scenario_of(output, rows, tables, children) {
            Ok(scenario) => Verdict::Violated {
                run,
                scenario: Some(Box::new(scenario)),
            },
            Err(why) => Verdict::NotJudged {
                why: format!(
                    "TLC found a run that breaks it, which is not read as a scenario every \
                     lane replays: {why}"
                ),
            },
        },
        other => other,
    }
}

/// The scenario of the behaviour TLC reports in `output`, the machine's rows
/// numbered as `rows` names them and its data written by the kinds its model
/// `tables` holds them in (docs/adr/0156, D17), and what came to a child of
/// `children` by the kinds of the child's (docs/adr/0261, D5).
pub(super) fn scenario_of(
    output: &str,
    rows: &[Option<Fired>],
    tables: &ModelTables,
    children: &[ChildModel],
) -> Result<RunTrace, String> {
    behaviour::read(output).and_then(|read| behaviour::scenario(&read, rows, tables, children))
}

/// What a run of TLC says of the property it checked: `holding` where it
/// holds, a violation where it ended with `violated` (TLC's status for the
/// kind of property checked), and nothing judged otherwise.
fn classify(answer: &tlc::Answer, violated: i32, holding: &Verdict) -> Verdict {
    match answer.status {
        tlc::HOLDS => holding.clone(),
        status if status == violated => Verdict::Violated {
            run: account(&answer.output),
            scenario: None,
        },
        status => Verdict::NotJudged {
            why: not_answered("the property", status, &answer.output),
        },
    }
}

/// What `AG EF` decided says of a `<sce:possible>`. Where it fails and a bound
/// of the exploration was reached, the bound may be what cut the way to a
/// state where the condition holds, so it is not judged: a violation is said
/// only of a space explored whole.
fn possible_verdict(possible: Result<bool, String>, holding: &Verdict) -> Verdict {
    match possible {
        Ok(true) => holding.clone(),
        Ok(false) => match holding {
            Verdict::HoldsOfTheWholeSpace => Verdict::Violated {
                run: "from a reachable state, no state where it holds can be reached".to_string(),
                scenario: None,
            },
            Verdict::HoldsWithin { bounds } => Verdict::NotJudged {
                why: format!(
                    "from a reachable state no state where it holds can be reached within {}, \
                     which may be what cut the way",
                    bounds.join("; ")
                ),
            },
            other => other.clone(),
        },
        Err(why) => Verdict::NotJudged { why },
    }
}

/// What TLC prints of a run rather than of its answer: how far the search
/// had gone and how fast when it printed that (`PROGRESS_STATS`, which TLC
/// prints once more at the end in its tool mode alone), how long the check
/// of the temporal properties took (`CHECKING_TEMPORAL_PROPS_END`), and how
/// long the run took (`FINISHED`). Two runs of one check by one worker
/// differ in these alone, and the counts at the end (`STATS`) say how far
/// the search went.
const OF_THE_RUN: &[u32] = &[
    tlc::code::PROGRESS_STATS,
    tlc::code::CHECKING_TEMPORAL_PROPS_END,
    tlc::code::FINISHED,
];

/// TLC's account of a violation: its report from the first error on, the
/// behaviour that shows it, in the form TLC prints outside its tool mode
/// ([`tlc::plain`]) without what it printed of the run ([`OF_THE_RUN`]),
/// cut to its last 8000 characters: the same for every run of one check by
/// one worker.
fn account(output: &str) -> String {
    let output = tlc::plain_leaving_out(output, OF_THE_RUN);
    let from = output.find("Error:").unwrap_or(0);
    let shown = &output[from..];
    let cut = shown.len().saturating_sub(8000);
    let start = (cut..=shown.len())
        .find(|at| shown.is_char_boundary(*at))
        .unwrap_or(shown.len());
    shown[start..].to_string()
}

/// Why a run of `module` is refused where TLC found that it gave a queue
/// more events than the capacity the machine's flat module holds
/// (`NoOverflow`, which every run checks, docs/adr/0156, D17), or of a copy
/// of a child (`CopiesNoOverflow`, docs/adr/0214, the amendment of
/// 2026-12-09, S20): past it the
/// queue is no longer Appendix D's, so the run says nothing of what it
/// checked, and no lane could replay its last step. None where TLC found no
/// such state.
fn overflowed(module: &str, answer: &tlc::Answer) -> Option<FormalError> {
    overflowed_past(module, answer, &[NO_OVERFLOW, COPIES_NO_OVERFLOW])
}

/// [`overflowed`] of a run whose invariants that no queue passes its
/// capacity are `invariants`: the machine's, and its copies' where it
/// composes a child (docs/adr/0214, S20); the self-composition's states it
/// of both copies (docs/adr/0151, D7 and D10).
fn overflowed_past(module: &str, answer: &tlc::Answer, invariants: &[&str]) -> Option<FormalError> {
    tlc::violated_invariants(&answer.output)
        .iter()
        .any(|name| invariants.contains(&name.as_str()))
        .then(|| FormalError::Verdict {
            manifest: module.to_string(),
            runs: 1,
            failures: vec![format!(
                "a run gives a queue more events than the capacity the model holds, past \
                 which the model is not Appendix D's: {}",
                account(&answer.output)
            )],
        })
}

/// The last lines of what TLC printed that a run which judged nothing is
/// told with, below the errors TLC named above them ([`not_answered`]).
const UNANSWERED_LINES: usize = 12;

/// Why a run judged nothing: what it was to decide, TLC's status, and what a
/// report shows of what TLC printed ([`tlc::reported`]): SANY's report of the
/// module it refused, or else each block above its last lines that names an
/// error, TLC's message and the places it was evaluating, then those lines
/// (docs/adr/0214, the amendment of 2026-12-11). The last lines alone are the
/// behaviour TLC printed after the error, which say nothing of it.
pub(super) fn not_answered(what: &str, status: i32, output: &str) -> String {
    let shown = tlc::reported(output, UNANSWERED_LINES);
    format!("TLC answered {status} where it was to decide {what}:\n{shown}")
}

#[cfg(test)]
mod tests {
    use super::super::json_object::Shape;
    use super::*;
    use crate::formal::tlc::said;
    use std::time::Duration;

    /// The generator the judgements of these tests are written by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// Turns red if the account of a violation keeps what TLC printed of the
    /// run rather than of its answer ([`OF_THE_RUN`]), so that two runs of
    /// one check by one worker give two accounts, or if it loses the counts
    /// at the end of the search.
    #[test]
    fn an_account_is_the_same_for_every_run_of_one_check() {
        let run = |at: &str, rate: u64, took: u64| {
            format!(
                "{}{}{}{}{}{}{}",
                said::invariant_violated("G"),
                said::behaviour_follows(),
                said::state(1, "<Initial predicate>", "/\\ x = 0"),
                said::message(
                    tlc::code::PROGRESS_STATS,
                    tlc::CLASS_NONE,
                    &format!(
                        "Progress(1) at {at}: 2 states generated ({rate} s/min), 1 distinct \
                         states found ({rate} ds/min), 0 states left on queue."
                    ),
                ),
                said::message(
                    tlc::code::CHECKING_TEMPORAL_PROPS_END,
                    tlc::CLASS_NONE,
                    &format!("Finished checking temporal properties in {took}s at {at}"),
                ),
                said::stats(2, 1, 0),
                said::message(
                    tlc::code::FINISHED,
                    tlc::CLASS_NONE,
                    &format!("Finished in {took}ms at ({at})"),
                ),
            )
        };
        let first = account(&run("2026-12-15 10:00:00", 120, 900));
        assert_eq!(first, account(&run("2026-12-15 10:00:07", 95, 1300)));
        assert!(
            first.starts_with("Error: Invariant G is violated."),
            "{first}"
        );
        assert!(
            first.ends_with(
                "2 states generated, 1 distinct states found, 0 states left on queue.\n"
            ),
            "{first}"
        );
        assert!(!first.contains("Progress("), "{first}");
        assert!(!first.contains("Finished in"), "{first}");
        assert!(!first.contains("Finished checking"), "{first}");
    }

    /// docs/adr/0156, D17: the judge's digest a verdict is recorded with is
    /// of the pinned Apalache, whose standard modules every run reads beside
    /// the semantics' values, as of the pinned TLC and Java. Turns red if
    /// `judge_digest` leaves the pinned Apalache out, so that a record
    /// judged on another Apalache would be read back as current.
    #[test]
    fn the_judges_digest_moves_with_the_pinned_apalache() {
        let pins = toolchain::pinned();
        let mut moved = pins.clone();
        moved.apalache.sha256 = "0".repeat(64);
        assert_ne!(pins.apalache.sha256, moved.apalache.sha256);
        assert_ne!(judge_digest(WRITER, &pins), judge_digest(WRITER, &moved));
        assert_eq!(tool_digest(WRITER), judge_digest(WRITER, &pins));
    }

    /// The judge's digest is of the generator it is handed. Turns red if
    /// `judge_digest` leaves the generator out, so that a record judged by
    /// another generator would be read back as current.
    #[test]
    fn the_judges_digest_moves_with_the_generator() {
        assert_ne!(tool_digest(WRITER), tool_digest(&"0".repeat(64)));
    }

    /// A run that passes a queue's capacity is refused by name, whatever it
    /// checked, and one that breaks only what it checked is not. Turns red if
    /// a violation of `NoOverflow` or of `CopiesNoOverflow` is read as one of
    /// the property the run checked, or another invariant's violation as a
    /// queue passed.
    #[test]
    fn a_run_that_passes_a_capacity_is_refused() {
        let answer = |output: &str| tlc::Answer {
            run: 1,
            status: tlc::SAFETY,
            output: output.to_string(),
            graph: None,
        };
        let passed = answer(&format!(
            "{}{}",
            said::invariant_violated(NO_OVERFLOW),
            said::behaviour_follows()
        ));
        match overflowed("turnstileProperties", &passed) {
            Some(FormalError::Verdict {
                manifest,
                runs,
                failures,
            }) => {
                assert_eq!(manifest, "turnstileProperties");
                assert_eq!(runs, 1);
                assert_eq!(failures.len(), 1, "{failures:?}");
                assert!(
                    failures[0].contains("more events than the capacity the model holds")
                        && failures[0].contains("Invariant NoOverflow is violated"),
                    "{failures:?}"
                );
            }
            other => panic!("expected formal/verdict, got {other:?}"),
        }
        // docs/adr/0214, the amendment of 2026-12-09, S20: a copy of a child's
        // queues is held to its slots as the machine's are.
        let copies = answer(&said::invariant_violated(COPIES_NO_OVERFLOW));
        assert!(
            overflowed("turnstileProperties", &copies).is_some(),
            "a copy's queue passed"
        );
        for output in [
            said::invariant_violated("Guarantee1"),
            said::held(9, 7),
            "Error: Invariant NoOverflow is violated.\n".to_string(),
        ] {
            assert!(
                overflowed("turnstileProperties", &answer(&output)).is_none(),
                "{output}"
            );
        }
    }

    /// One change of a valid record the schema must refuse, by what it breaks.
    type Mutation = (&'static str, fn(&mut serde_json::Value));

    fn schema() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../../../schemas/sce-formal-verdicts.v1.schema.json"
        ))
        .expect("the verdicts schema is JSON")
    }

    fn digests() -> Digests {
        Digests {
            machine: "a".repeat(64),
            properties: "b".repeat(64),
            exploration: "c".repeat(64),
            tool: "d".repeat(64),
        }
    }

    fn judgement(verdicts: Vec<(&str, &str, Verdict)>) -> Judgement {
        Judgement {
            record: RECORD.to_string(),
            v: VERSION,
            generator: WRITER.to_string(),
            digests: digests(),
            macrosteps: Verdict::HoldsWithin {
                bounds: vec!["the most events from outside (4)".to_string()],
            },
            settles: None,
            capacities: None,
            not_discharged: vec!["ENV-1".to_string()],
            invariants: Vec::new(),
            verdicts: verdicts
                .into_iter()
                .map(|(req, form, verdict)| PropertyVerdict {
                    req: req.to_string(),
                    form: form.to_string(),
                    verdict,
                    witness: None,
                })
                .collect(),
            coverage: None,
            unexplored_members: Vec::new(),
        }
    }

    /// docs/adr/0115, D16: an invariant's verdict is recorded apart from the
    /// guarantees', and an invariant that is violated, vacuous or broken by
    /// no alteration fails the judgement as a guarantee does; its violation
    /// is a scenario, and a record reads it back. Turns red if `failure`,
    /// `scenarios` or the coverage reads the guarantees alone, or the record
    /// drops the invariants.
    #[test]
    fn an_invariant_fails_a_judgement_as_a_guarantee_does() {
        let held = judgement(vec![("R1", "always", Verdict::HoldsOfTheWholeSpace)]);
        let invariant = |verdict| PropertyVerdict {
            req: "kept".to_string(),
            form: "invariant".to_string(),
            verdict,
            witness: None,
        };
        let broken = Judgement {
            invariants: vec![invariant(Verdict::Violated {
                run: "Error: Invariant Invariant1 is violated.".to_string(),
                scenario: Some(scenario()),
            })],
            ..held.clone()
        };
        assert!(matches!(
            broken.failure("p.scxml"),
            Some(FormalError::Verdict { failures, .. })
                if failures == ["kept (<sce:invariant>): violated"]
        ));
        let named: Vec<String> = broken
            .scenarios()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(named, ["kept.scenario.json"]);
        let text = broken.to_text();
        let read: Judgement = serde_json::from_str(&text).expect("the record reads back");
        assert_eq!(read.invariants, broken.invariants);
        assert_eq!(read.verdicts, broken.verdicts);

        let vacuous = Judgement {
            invariants: vec![invariant(Verdict::Vacuous {
                part: "takes".to_string(),
                by: true,
            })],
            ..held.clone()
        };
        assert!(matches!(
            vacuous.failure("p.scxml"),
            Some(FormalError::PropertyRefused { .. })
        ));

        let unbroken = Judgement {
            invariants: vec![invariant(Verdict::HoldsOfTheWholeSpace)],
            coverage: Some(Coverage {
                alterations: vec![AlterationVerdict {
                    alteration: "the transition out of free taken out".to_string(),
                    noticed_by: vec!["R1".to_string()],
                    not_judged: None,
                }],
            }),
            ..held
        };
        match unbroken.failure("p.scxml") {
            Some(FormalError::PropertyRefused { refusals, .. }) => {
                assert_eq!(refusals, [format!("`kept` (<sce:invariant>): {UNBROKEN}")]);
            }
            other => panic!("expected formal/property-refused, got {other:?}"),
        }
    }

    /// A scenario of two steps: the start, and `go` from outside taken.
    fn scenario() -> Box<RunTrace> {
        Box::new(
            RunTrace::from_json(
                r#"{"version": 3, "lane": "model", "steps": [
                    {"kind": "start", "entered": ["a"], "configuration": ["a"],
                     "datamodel": null, "called": []},
                    {"kind": "external", "event": "go", "data": null,
                     "fired": [{"source": "a", "index": 0}],
                     "exited": ["a"], "entered": ["b"], "configuration": ["b"],
                     "datamodel": null, "called": []}],
                   "inputs": [{"kind": "arrive", "after": 1, "event": "go", "data": null}]}"#,
            )
            .expect("a scenario"),
        )
    }

    fn every_verdict() -> Judgement {
        let mut every = judgement(vec![
            ("R1", "always", Verdict::HoldsOfTheWholeSpace),
            (
                "R2",
                "leads-to",
                Verdict::HoldsWithin {
                    bounds: vec!["the most events from outside (4)".to_string()],
                },
            ),
            (
                "R3",
                "step",
                Verdict::Violated {
                    run: "Error: Invariant Guarantee3 is violated.".to_string(),
                    scenario: Some(scenario()),
                },
            ),
            (
                "R4",
                "recurs",
                Verdict::Vacuous {
                    part: "In('a')".to_string(),
                    by: false,
                },
            ),
            (
                "R5",
                "possible",
                Verdict::NotJudged {
                    why: "TLC answered 75".to_string(),
                },
            ),
        ]);
        every.unexplored_members = vec![UnexploredMember {
            member: "due".to_string(),
            of: "_event.data.extra".to_string(),
            missing: vec![Shape::Absent, Shape::Null, Shape::Scalar, Shape::Nested],
        }];
        every
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(VERDICTS_SCHEMA_STATUS),
            "schemas/sce-formal-verdicts.v1.schema.json x-sce-schema-status disagrees with \
             VERDICTS_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    /// Turns red if the record leaves its schema: a field renamed, a verdict
    /// spelled otherwise, or the version moved on one side alone.
    #[test]
    fn a_record_validates_against_the_wire_schema() {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the verdicts schema compiles");
        let instance: serde_json::Value =
            serde_json::from_str(&every_verdict().to_text()).expect("the record is JSON");
        let found: Vec<String> = match validator.validate(&instance) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        assert!(found.is_empty(), "{found:?}");
        let mut other = instance.clone();
        other["verdicts"][0]["verdict"] = serde_json::json!("proved");
        assert!(
            validator.validate(&other).is_err(),
            "a verdict the judge does not say must be refused"
        );
        assert_eq!(
            schema["properties"]["v"]["const"].as_u64(),
            Some(u64::from(VERSION))
        );
    }

    /// Turns red if the schema accepts a record the judge never writes: each
    /// case changes one field of a record first shown valid, a stamp that
    /// names no producer among them.
    #[test]
    fn the_verdicts_schema_rejects_what_the_judge_does_not_write() {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the verdicts schema compiles");
        let valid: serde_json::Value =
            serde_json::from_str(&every_verdict().to_text()).expect("the record is JSON");
        assert_eq!(
            valid["unexplored_members"],
            serde_json::json!([{
                "member": "due",
                "of": "_event.data.extra",
                "missing": ["absent", "null", "scalar", "nested"],
            }]),
            "each shape of a member stands in the record by its own word"
        );
        assert!(
            validator.validate(&valid).is_ok(),
            "the control record must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 8] = [
            ("a shape no member has", |record| {
                record["unexplored_members"][0]["missing"] = serde_json::json!(["empty"]);
            }),
            ("a member read that lacks no shape", |record| {
                record["unexplored_members"][0]["missing"] = serde_json::json!([]);
            }),
            ("a record without the generator stamp", |record| {
                record
                    .as_object_mut()
                    .expect("a record is an object")
                    .remove("generator");
            }),
            ("a stamp that is a crate version", |record| {
                record["generator"] = serde_json::json!("0.1.0");
            }),
            ("a digest that is no sha256", |record| {
                record["digests"]["machine"] = serde_json::json!("abc");
            }),
            ("a verdict the judge does not say", |record| {
                record["verdicts"][0]["verdict"] = serde_json::json!("proved");
            }),
            ("a form no property is written in", |record| {
                record["verdicts"][0]["form"] = serde_json::json!("eventually");
            }),
            ("a member the record does not have", |record| {
                record["note"] = serde_json::json!("x");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(
                validator.validate(&changed).is_err(),
                "{case} must be refused"
            );
        }
    }

    /// Turns red if a recorded judgement is read for documents or a judge it
    /// was not made of: a verdict of another digest is none.
    #[test]
    fn a_verdict_of_another_digest_is_not_read() {
        let recorded = every_verdict();
        let text = recorded.to_text();
        assert_eq!(read_record(&text, &digests()), Ok(recorded));
        for (moved, word) in [
            (
                Digests {
                    machine: "e".repeat(64),
                    ..digests()
                },
                "the machine",
            ),
            (
                Digests {
                    properties: "e".repeat(64),
                    ..digests()
                },
                "the properties",
            ),
            (
                Digests {
                    exploration: "e".repeat(64),
                    ..digests()
                },
                "the exploration",
            ),
            (
                Digests {
                    tool: "e".repeat(64),
                    ..digests()
                },
                "the judge",
            ),
        ] {
            let refused = read_record(&text, &moved).expect_err("a record of other digests");
            assert_eq!(refused.len(), 1, "{refused:?}");
            assert!(
                refused[0].starts_with(&format!("judged {word} of digest "))
                    && refused[0].ends_with("a verdict of another digest is none"),
                "{refused:?}"
            );
        }
        assert!(read_record("{}", &digests()).is_err());
    }

    /// Turns red if the features a machine is built with, or the processors
    /// its host is declared to serve (docs/adr/0214, D2), stop being part of
    /// its digest, if one build listed in two orders has two digests, if a
    /// feature and a processor of one name are one digest, or if a machine
    /// built with neither stops having the digest of its document.
    #[test]
    fn the_machine_digest_covers_the_features_it_is_built_with() {
        fn of(text: &str, features: Option<&[&str]>, served: &[&str]) -> String {
            let owned = |names: &[&str]| -> Vec<String> {
                names.iter().map(|name| name.to_string()).collect()
            };
            let features = features.map(owned);
            let served = owned(served);
            machine_digest(text, features.as_deref(), &served)
        }
        let unnamed = of("m", None, &[]);
        assert_eq!(unnamed, digest(&[b"m".as_slice()]));
        let none_on = of("m", Some(&[]), &[]);
        let alarm = of("m", Some(&["alarm"]), &[]);
        let both = of("m", Some(&["alarm", "chime"]), &[]);
        assert_eq!(both, of("m", Some(&["chime", "alarm"]), &[]));
        let shifted = of("mfeatures", Some(&[]), &[]);
        let served = of("m", None, &["alarm"]);
        let served_two = of("m", None, &["alarm", "chime"]);
        assert_eq!(served_two, of("m", None, &["chime", "alarm"]));
        let all = [
            &unnamed,
            &none_on,
            &alarm,
            &both,
            &shifted,
            &served,
            &served_two,
        ];
        for (at, one) in all.iter().enumerate() {
            assert_eq!(one.len(), 64);
            for other in &all[at + 1..] {
                assert_ne!(one, other);
            }
        }
    }

    /// Turns red if the observers stop being part of what a properties
    /// document is judged as, or two documents' parts may be shifted into one
    /// digest.
    #[test]
    fn the_properties_digest_covers_each_observer_by_its_name() {
        let alone = properties_digest("p", &[], &[]);
        let observed = properties_digest("p", &[("since", "s")], &[]);
        let renamed = properties_digest("p", &[("after", "s")], &[]);
        let edited = properties_digest("p", &[("since", "t")], &[]);
        let shifted = properties_digest("ps", &[("ince", "s")], &[]);
        let all = [&alone, &observed, &renamed, &edited, &shifted];
        for (at, one) in all.iter().enumerate() {
            assert_eq!(one.len(), 64);
            for other in &all[at + 1..] {
                assert_ne!(one, other);
            }
        }
    }

    /// docs/adr/0156, D6: the promise a refinement names is part of what the
    /// properties say. Turns red if a module of the promise, its name or its
    /// text, stops moving the digest, if a promise may be read as an
    /// observer, or if a document that declares no refinement stops having the
    /// digest it had before refinements were declared.
    #[test]
    fn the_properties_digest_covers_each_module_of_the_promise() {
        let alone = properties_digest("p", &[], &[]);
        assert_eq!(alone, digest(&[b"p".as_slice()]));
        let promised = properties_digest("p", &[], &[("Service", "s")]);
        let renamed = properties_digest("p", &[], &[("Other", "s")]);
        let edited = properties_digest("p", &[], &[("Service", "t")]);
        let extended = properties_digest("p", &[], &[("Service", "s"), ("Base", "b")]);
        let observed = properties_digest("p", &[("Service", "s")], &[]);
        let all = [&alone, &promised, &renamed, &edited, &extended, &observed];
        for (at, one) in all.iter().enumerate() {
            assert_eq!(one.len(), 64);
            for other in &all[at + 1..] {
                assert_ne!(one, other);
            }
        }
    }

    /// docs/adr/0156, D6: a refinement's verdict is recorded in its own form,
    /// and a vacuous one is refused by name. Turns red if the schema refuses
    /// the form, or if the refusal names the refinement otherwise.
    #[test]
    fn a_refinement_is_recorded_in_its_form() {
        let vacuous = judgement(vec![(
            "REF-1",
            "refines",
            Verdict::Vacuous {
                part: "every step of TurnstileService".to_string(),
                by: false,
            },
        )]);
        assert_eq!(schema_errors(&vacuous.to_text()), Vec::<String>::new());
        match vacuous.failure("p.scxml") {
            Some(FormalError::PropertyRefused { refusals, .. }) => assert_eq!(
                refusals,
                ["`REF-1` (<sce:refines>): vacuous: it holds though `every step of TurnstileService` is replaced by false, so it passes for nothing in that part"]
            ),
            other => panic!("expected formal/property-refused, got {other:?}"),
        }
        let held = judgement(vec![("REF-1", "refines", Verdict::HoldsOfTheWholeSpace)]);
        assert_eq!(schema_errors(&held.to_text()), Vec::<String>::new());
        assert!(held.failure("p.scxml").is_none());
    }

    /// docs/adr/0151, D7 and D10: a statement of two runs is recorded in its
    /// own form, held and violated alike. Turns red if the schema refuses the
    /// form the judge writes for it.
    #[test]
    fn a_statement_of_two_runs_is_recorded_in_its_form() {
        let form = super::super::properties::NONINTERFERENCE_FORM;
        let held = judgement(vec![("NI-1", form, Verdict::HoldsOfTheWholeSpace)]);
        assert_eq!(schema_errors(&held.to_text()), Vec::<String>::new());
        assert!(held.failure("p.scxml").is_none());
    }

    /// Turns red if a violation or a property not judged is let through, a
    /// vacuous property is told as holding, or one kind of failure hides the
    /// other's names.
    #[test]
    fn a_failure_names_each_violation_and_each_vacuous_property() {
        match every_verdict().failure("p.scxml") {
            Some(FormalError::Verdict {
                manifest,
                runs,
                failures,
            }) => {
                assert_eq!(manifest, "p.scxml");
                assert_eq!(runs, 6);
                assert_eq!(
                    failures,
                    [
                        "R3 (<sce:step>): violated",
                        "R5 (<sce:possible>): not judged: TLC answered 75"
                    ]
                );
            }
            other => panic!("expected formal/verdict, got {other:?}"),
        }
        let vacuous = judgement(vec![
            ("R1", "always", Verdict::HoldsOfTheWholeSpace),
            (
                "R4",
                "recurs",
                Verdict::Vacuous {
                    part: "In('a')".to_string(),
                    by: false,
                },
            ),
        ]);
        match vacuous.failure("p.scxml") {
            Some(FormalError::PropertyRefused { refusals, .. }) => assert_eq!(
                refusals,
                ["`R4` (<sce:recurs>): vacuous: it holds though `In('a')` is replaced by false, so it passes for nothing in that part"]
            ),
            other => panic!("expected formal/property-refused, got {other:?}"),
        }
        let holding = judgement(vec![("R1", "always", Verdict::HoldsOfTheWholeSpace)]);
        assert!(holding.failure("p.scxml").is_none());
        let endless = Judgement {
            macrosteps: Verdict::Violated {
                run: "Error: Temporal properties were violated.".to_string(),
                scenario: None,
            },
            ..holding
        };
        assert!(matches!(
            endless.failure("p.scxml"),
            Some(FormalError::Verdict { failures, .. })
                if failures == ["every macrostep ends: violated"]
        ));
    }

    /// Turns red if a run's status is read as another verdict than TLC's own:
    /// a violation of the kind checked, a hold, or no answer.
    #[test]
    fn a_run_is_read_by_its_status() {
        let answer = |status: i32, output: &str| tlc::Answer {
            run: 1,
            status,
            output: output.to_string(),
            graph: None,
        };
        let holding = Verdict::HoldsWithin {
            bounds: vec!["the most events from outside (2)".to_string()],
        };
        assert_eq!(
            classify(&answer(tlc::HOLDS, ""), tlc::SAFETY, &holding),
            holding
        );
        assert_eq!(
            classify(
                &answer(
                    tlc::SAFETY,
                    "Model checking\nError: Invariant G is violated.\nState 1"
                ),
                tlc::SAFETY,
                &holding
            ),
            Verdict::Violated {
                run: "Error: Invariant G is violated.\nState 1".to_string(),
                scenario: None,
            }
        );
        assert!(matches!(
            classify(&answer(tlc::SAFETY, "Error"), tlc::LIVENESS, &holding),
            Verdict::NotJudged { why } if why.starts_with("TLC answered 12 where it was to decide")
        ));
    }

    /// Turns red if a run whose module SANY refused is told by the last lines
    /// TLC printed (SANY's abort, `Could not parse module`) in place of
    /// SANY's report of what it refused, or a run SANY refused nothing in
    /// loses those last lines.
    #[test]
    fn a_run_sany_refused_is_told_by_sanys_report() {
        let refused = "Parsing file /tmp/tlc-1/X.tla\n\
                       ***Parse Error***\n\
                       Encountered \"NoEvent\" at line 32, column 45 and token \"}\"\n\
                       \n\
                       Residual stack trace follows:\n\
                       Definition starting at line 32, column 1.\n\
                       \n\
                       Could not parse module X from file /tmp/tlc-1/X.tla\n\
                       Error: Parsing or semantic analysis failed.\n";
        assert_eq!(
            not_answered("the property", tlc::SANY_REFUSED, refused),
            "TLC answered 150 where it was to decide the property:\n\
             Parsing file /tmp/tlc-1/X.tla\n\
             ***Parse Error***\n\
             Encountered \"NoEvent\" at line 32, column 45 and token \"}\""
        );
        let ended = (1..=14)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let last: Vec<String> = (3..=14).map(|line| format!("line {line}")).collect();
        assert_eq!(
            not_answered("the property", 75, &ended),
            format!(
                "TLC answered 75 where it was to decide the property:\n{}",
                last.join("\n")
            )
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-11: a run that ends without a
    /// verdict (an evaluation error, 75) is told by the block above its last
    /// lines that names the error, from TLC's `Error:` line, or the
    /// `Attempted to ...` message it printed without one, through the places
    /// it was evaluating, and then by its last lines, which are the behaviour
    /// that reached the error. Turns red if `not_answered` keeps the last
    /// lines alone (the trace with no error), or a block opened by
    /// `Attempted to` is not shown (`tlc::opens_error_block`).
    #[test]
    fn a_run_that_ends_without_a_verdict_is_told_by_the_error_tlc_named() {
        let opening = [
            "Starting... (2026-12-11 10:00:00)",
            "Computing initial states...",
        ];
        let error = [
            "Error: TLC threw an unexpected exception.",
            "This was probably caused by an error in the spec or model.",
            "See the User Output or TLC Console for clues to what happened.",
            "The exception was a java.lang.RuntimeException",
            ": Attempted to check equality of string \"\" with non-string:",
            "<<>>",
            "The error occurred when TLC was evaluating the nested",
            "expressions at the following positions:",
            "0. Line 71, column 5 to line 74, column 20 in keeperProperties",
            "1. Line 20, column 13 to line 20, column 24 in KeeperService",
            "",
        ];
        let behaviour = [
            "Error: The behavior up to this point is:",
            "State 1: <Initial predicate>",
            "/\\ who = <<>>",
        ];
        let last: Vec<String> = (2..=5)
            .flat_map(|state| {
                [
                    format!("/\\ answer = <<{state}>>"),
                    format!(
                        "State {state}: <PExternal line 90, col 1 to line 90, col 60 of module \
                         keeperProperties>"
                    ),
                    format!("/\\ who = <<{state}>>"),
                ]
            })
            .collect();
        assert_eq!(last.len(), UNANSWERED_LINES);
        let printed: Vec<String> = opening
            .iter()
            .chain(&error)
            .chain(&behaviour)
            .map(|line| line.to_string())
            .chain(last.iter().cloned())
            .collect();
        let told: Vec<String> = error
            .iter()
            .chain(&behaviour[..1])
            .chain(&["..."])
            .map(|line| line.to_string())
            .chain(last.iter().cloned())
            .collect();
        assert_eq!(
            not_answered("the property", 75, &printed.join("\n")),
            format!(
                "TLC answered 75 where it was to decide the property:\n{}",
                told.join("\n")
            )
        );

        let unopened = [
            "Attempted to apply function:",
            "<<1, 2>>",
            "to argument 3, which is not in the domain of the function.",
            "The error occurred when TLC was evaluating the nested",
            "expressions at the following positions:",
            "0. Line 26, column 9 to line 29, column 22 in M",
        ];
        let printed: Vec<String> = opening
            .iter()
            .chain(&unopened)
            .chain(&behaviour[1..])
            .map(|line| line.to_string())
            .chain(last.iter().cloned())
            .collect();
        let told: Vec<String> = unopened
            .iter()
            .chain(&["..."])
            .map(|line| line.to_string())
            .chain(last.iter().cloned())
            .collect();
        assert_eq!(
            not_answered("the property", 75, &printed.join("\n")),
            format!(
                "TLC answered 75 where it was to decide the property:\n{}",
                told.join("\n")
            )
        );
    }

    /// Turns red if a possibility that fails where a bound was reached is told
    /// as violated, or one that fails over a space explored whole is not.
    #[test]
    fn a_possibility_is_violated_only_over_a_space_explored_whole() {
        let within = Verdict::HoldsWithin {
            bounds: vec!["the most events from outside (2)".to_string()],
        };
        assert_eq!(possible_verdict(Ok(true), &within), within);
        assert!(matches!(
            possible_verdict(Ok(false), &within),
            Verdict::NotJudged { .. }
        ));
        assert!(matches!(
            possible_verdict(Ok(false), &Verdict::HoldsOfTheWholeSpace),
            Verdict::Violated { .. }
        ));
        assert_eq!(
            possible_verdict(Err("no graph".to_string()), &within),
            Verdict::NotJudged {
                why: "no graph".to_string()
            }
        );
    }

    /// docs/adr/0115, D15: a set of values the exploration names that is not
    /// every value of its kind is a bound every run chooses from, named
    /// beside the bounds the search reached, and a verdict that does not
    /// hold is left as it is. Turns red if the named sets are dropped, named
    /// in place of a bound reached, or turn a violation into a verdict that
    /// holds.
    #[test]
    fn a_verdict_that_holds_holds_within_the_values_the_exploration_names() {
        let named = vec!["the values of `ready` the exploration names (1)".to_string()];
        let most = || "the most events from outside (2)".to_string();
        assert_eq!(
            within_named(Verdict::HoldsOfTheWholeSpace, &[]),
            Verdict::HoldsOfTheWholeSpace
        );
        assert_eq!(
            within_named(Verdict::HoldsOfTheWholeSpace, &named),
            Verdict::HoldsWithin {
                bounds: named.clone()
            }
        );
        assert_eq!(
            within_named(
                Verdict::HoldsWithin {
                    bounds: vec![most()]
                },
                &named
            ),
            Verdict::HoldsWithin {
                bounds: vec![most(), named[0].clone()]
            }
        );
        let violated = Verdict::Violated {
            run: "a run".to_string(),
            scenario: None,
        };
        assert_eq!(within_named(violated.clone(), &named), violated);
    }

    /// docs/adr/0214, D16: a search in which a count a guarantee of the order
    /// of sends compares reached its hold names that hold, by the most
    /// events that come, beside the bounds it reached already. Turns red if
    /// the hold is named by other words or another number, or named in place
    /// of the most events from outside.
    #[test]
    fn a_verdict_names_the_hold_an_order_of_sends_reached() {
        let hold = order_hold(2);
        assert_eq!(
            hold,
            "the most sends of an event an order of sends counts (2)"
        );
        let most = "the most events from outside (2)".to_string();
        assert_eq!(
            within_named(
                Verdict::HoldsWithin {
                    bounds: vec![most.clone()]
                },
                std::slice::from_ref(&hold)
            ),
            Verdict::HoldsWithin {
                bounds: vec![most, hold.clone()]
            }
        );
        assert_eq!(
            within_named(Verdict::HoldsOfTheWholeSpace, std::slice::from_ref(&hold)),
            Verdict::HoldsWithin { bounds: vec![hold] }
        );
    }

    /// docs/adr/0156, D17: a search that withheld a step at TLC's integers
    /// names `integer-range` beside the bounds it reached, and a
    /// `<sce:possible>` that fails there is not judged; one that could not
    /// say whether it withheld one judges nothing. Turns red if the bound is
    /// dropped, named in place of another, or named where no step was
    /// withheld, if an unanswered run is read as one that held, or if an
    /// earlier reason nothing was judged is replaced.
    #[test]
    fn a_search_that_withheld_a_step_at_tlcs_integers_holds_within_them() {
        let most = || "the most events from outside (2)".to_string();
        assert_eq!(
            within_integer_range(Verdict::HoldsOfTheWholeSpace, Ok(false)),
            Verdict::HoldsOfTheWholeSpace
        );
        let reached = within_integer_range(Verdict::HoldsOfTheWholeSpace, Ok(true));
        assert_eq!(
            reached,
            Verdict::HoldsWithin {
                bounds: vec![INTEGER_RANGE.to_string()]
            }
        );
        assert_eq!(
            within_integer_range(
                Verdict::HoldsWithin {
                    bounds: vec![most()]
                },
                Ok(true)
            ),
            Verdict::HoldsWithin {
                bounds: vec![most(), INTEGER_RANGE.to_string()]
            }
        );
        assert_eq!(
            within_integer_range(
                Verdict::HoldsWithin {
                    bounds: vec![most()]
                },
                Ok(false)
            ),
            Verdict::HoldsWithin {
                bounds: vec![most()]
            }
        );
        assert_eq!(
            within_integer_range(Verdict::HoldsOfTheWholeSpace, Err("no answer".to_string())),
            Verdict::NotJudged {
                why: "no answer".to_string()
            }
        );
        let earlier = Verdict::NotJudged {
            why: "earlier".to_string(),
        };
        assert_eq!(
            within_integer_range(earlier.clone(), Err("later".to_string())),
            earlier
        );
        assert!(matches!(
            possible_verdict(Ok(false), &reached),
            Verdict::NotJudged { why } if why.contains(INTEGER_RANGE)
        ));
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S25: a search that withheld
    /// a hand-off to a child names `hand-off-withheld` after the bounds it
    /// reached, TLC's integers among them, and nothing where it was not
    /// withheld. Turns red if the bound is dropped, named where no hand-off
    /// was withheld, or put before the bounds already reached.
    #[test]
    fn a_search_that_withheld_a_hand_off_holds_within_that_bound() {
        let reached = within_integer_range(Verdict::HoldsOfTheWholeSpace, Ok(true));
        assert_eq!(
            within_bound(reached.clone(), Ok(false), HAND_OFF_BOUND),
            reached
        );
        assert_eq!(
            within_bound(reached, Ok(true), HAND_OFF_BOUND),
            Verdict::HoldsWithin {
                bounds: vec![INTEGER_RANGE.to_string(), HAND_OFF_BOUND.to_string()]
            }
        );
        assert_eq!(HAND_OFF_BOUND, "hand-off-withheld");
    }

    /// docs/adr/0156, D17: a model that writes a literal TLC cannot hold is
    /// run by no TLC, each such literal named, and one that writes none is
    /// run. Turns red if the run is made, if a literal goes unnamed, or if a
    /// model of no such literal is refused.
    #[test]
    fn a_literal_past_tlcs_integers_refuses_tlcs_run_by_name() {
        let model = |past_tlc: Vec<i128>| DocumentModel {
            module: "Counter".to_string(),
            text: String::new(),
            flat: String::new(),
            timed: String::new(),
            assumptions: String::new(),
            tables: super::super::document_model::ModelTables {
                past_tlc,
                ..Default::default()
            },
        };
        match beyond_tlc(
            "CounterProperties",
            &model(vec![3_000_000_000, -3_000_000_000]),
        ) {
            Some(FormalError::ToolUnavailable { tool, detail }) => {
                assert_eq!(tool, "TLC");
                assert!(
                    detail.starts_with("CounterProperties extends the model Counter, which writes the literal 3000000000, the literal -3000000000, past the integers TLC holds (-2147483648 to 2147483647)"),
                    "{detail}"
                );
            }
            other => panic!("expected TLC's run refused, got {other:?}"),
        }
        assert!(beyond_tlc("CounterProperties", &model(Vec::new())).is_none());
    }

    /// What the wire schema finds wrong with the record `text`.
    fn schema_errors(text: &str) -> Vec<String> {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the verdicts schema compiles");
        let instance: serde_json::Value = serde_json::from_str(text).expect("the record is JSON");
        let found: Vec<String> = match validator.validate(&instance) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        found
    }

    /// Turns red if a violation's scenario or a possibility's witness is
    /// dropped from the record, read back as another run, or named by another
    /// file than a lane reads it from.
    #[test]
    fn a_scenario_is_recorded_with_its_verdict() {
        let mut recorded = every_verdict();
        recorded.verdicts[0].witness = Some(scenario());
        recorded.macrosteps = Verdict::Violated {
            run: "Error: Temporal properties were violated.".to_string(),
            scenario: Some(scenario()),
        };
        let text = recorded.to_text();
        assert!(text.contains("\"inputs\""), "{text}");
        assert_eq!(read_record(&text, &digests()), Ok(recorded.clone()));
        assert_eq!(schema_errors(&text), Vec::<String>::new());
        let named: Vec<String> = recorded
            .scenarios()
            .into_iter()
            .map(|(name, run)| {
                assert_eq!(run, &*scenario());
                name
            })
            .collect();
        assert_eq!(
            named,
            [
                "macrosteps.scenario.json",
                "R1.scenario.json",
                "R3.scenario.json"
            ]
        );
    }

    /// Turns red if a violation whose behaviour cannot be read as a scenario
    /// is told as violated, or one whose behaviour can is told without it.
    #[test]
    fn a_violation_no_lane_could_replay_is_not_judged() {
        let violated = Verdict::Violated {
            run: "Error: Invariant G is violated.".to_string(),
            scenario: None,
        };
        assert!(matches!(
            with_scenario(
                violated.clone(),
                &said::invariant_violated("G"),
                &[],
                &ModelTables::default(),
                &[]
            ),
            Verdict::NotJudged { why }
                if why.starts_with("TLC found a run that breaks it, which is not read as a scenario")
        ));
        let output = format!(
            "{}{}{}{}",
            said::invariant_violated("G"),
            said::behaviour_follows(),
            said::state(
                1,
                "<Initial predicate>",
                "/\\ active = [s_a |-> FALSE]\n\
                 /\\ told = [exited |-> <<>>, fired |-> <<>>, entered |-> <<>>]"
            ),
            said::state(
                2,
                "<PStart line 1, col 1 to line 1, col 9 of module M>",
                "/\\ active = [s_a |-> TRUE]\n\
                 /\\ told = [exited |-> <<>>, fired |-> <<1>>, entered |-> <<\"a\">>, called |-> <<>>]"
            )
        );
        match with_scenario(violated, &output, &[], &ModelTables::default(), &[]) {
            Verdict::Violated {
                scenario: Some(run),
                ..
            } => assert_eq!(run.steps.len(), 1),
            other => panic!("expected a violation with its scenario, got {other:?}"),
        }
        assert_eq!(
            with_scenario(
                Verdict::HoldsOfTheWholeSpace,
                "",
                &[],
                &ModelTables::default(),
                &[]
            ),
            Verdict::HoldsOfTheWholeSpace
        );
    }

    /// Turns red if a guarantee no alteration of the machine breaks passes,
    /// one an alteration breaks is refused, or an alteration no guarantee
    /// notices goes unlisted.
    #[test]
    fn a_guarantee_no_alteration_breaks_is_refused_by_name() {
        let held = judgement(vec![
            ("R1", "always", Verdict::HoldsOfTheWholeSpace),
            ("R2", "leads-to", Verdict::HoldsOfTheWholeSpace),
        ]);
        let altered = |noticed_by: &[&str]| Coverage {
            alterations: vec![
                AlterationVerdict {
                    alteration: "transition 0 of state `a` taken out".to_string(),
                    noticed_by: noticed_by.iter().map(|req| req.to_string()).collect(),
                    not_judged: None,
                },
                AlterationVerdict {
                    alteration: "action 0 of the <onentry> 0 of state `b` taken out".to_string(),
                    noticed_by: Vec::new(),
                    not_judged: None,
                },
            ],
        };
        let partly = Judgement {
            coverage: Some(altered(&["R2"])),
            ..held.clone()
        };
        match partly.failure("p.scxml") {
            Some(FormalError::PropertyRefused { refusals, .. }) => {
                assert_eq!(refusals, [format!("`R1` (<sce:always>): {UNBROKEN}")]);
            }
            other => panic!("expected formal/property-refused, got {other:?}"),
        }
        let whole = Judgement {
            coverage: Some(altered(&["R1", "R2"])),
            ..held
        };
        assert!(whole.failure("p.scxml").is_none());
        let unnoticed: Vec<&str> = whole
            .coverage
            .as_ref()
            .expect("a coverage")
            .unnoticed()
            .map(|altered| altered.alteration.as_str())
            .collect();
        assert_eq!(
            unnoticed,
            ["action 0 of the <onentry> 0 of state `b` taken out"]
        );
        let text = whole.to_text();
        assert_eq!(read_record(&text, &digests()), Ok(whole.clone()));
        assert_eq!(schema_errors(&text), Vec::<String>::new());
    }

    /// docs/adr/0115, D15: under the environment that waits the judgement
    /// holds whether the machine settles again and whether it keeps within
    /// its declared capacities. Turns red if either is dropped from the
    /// record or the schema, read back as another, let through when it fails,
    /// reported on another line or out of order, or if its scenario is filed
    /// under another name.
    #[test]
    fn the_verdicts_of_the_environment_that_waits_are_recorded_and_reported() {
        use crate::formal::properties::ARRIVAL_SETTLED;

        let mut waits = judgement(vec![("R1", "leads-to", Verdict::HoldsOfTheWholeSpace)]);
        waits.not_discharged = vec![ARRIVAL_SETTLED.to_string(), "ENV-1".to_string()];
        waits.settles = Some(Verdict::Violated {
            run: "Error: Temporal properties were violated.".to_string(),
            scenario: Some(scenario()),
        });
        waits.capacities = Some(Verdict::HoldsOfTheWholeSpace);
        let text = waits.to_text();
        assert!(text.contains("\"settles\""), "{text}");
        assert_eq!(schema_errors(&text), Vec::<String>::new());
        assert_eq!(read_record(&text, &digests()), Ok(waits.clone()));
        match waits.failure("p.scxml") {
            Some(FormalError::Verdict { runs, failures, .. }) => {
                assert_eq!(runs, 4);
                assert_eq!(failures, ["the machine settles again: violated"]);
            }
            other => panic!("expected formal/verdict, got {other:?}"),
        }
        let named: Vec<String> = waits
            .scenarios()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(named, ["settles.scenario.json"]);
        let mut lines: Vec<String> = Vec::new();
        let mut out = |line: &str| lines.push(line.to_string());
        let mut detail = |_: &str| {};
        report(
            &waits,
            &mut Report {
                out: &mut out,
                detail: &mut detail,
            },
        );
        assert_eq!(
            lines,
            [
                "every macrostep ends: holds within: the most events from outside (4) reached",
                "the machine settles again: violated",
                "the queues stay within their declared capacities: holds of the whole space",
                "assumed and not discharged: <sce:arrival when=\"settled\"/>, ENV-1",
                "R1 (<sce:leads-to>): holds of the whole space",
            ]
        );
        let passed = Judgement {
            settles: Some(Verdict::HoldsOfTheWholeSpace),
            capacities: Some(Verdict::Violated {
                run: "Error: Invariant QueueKept is violated.".to_string(),
                scenario: Some(scenario()),
            }),
            ..waits
        };
        assert!(matches!(
            passed.failure("p.scxml"),
            Some(FormalError::Verdict { failures, .. })
                if failures == ["the queues stay within their declared capacities: violated"]
        ));
        let named: Vec<String> = passed
            .scenarios()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(named, ["capacities.scenario.json"]);
        let counted = judgement(vec![("R1", "leads-to", Verdict::HoldsOfTheWholeSpace)]);
        assert!(
            !counted.to_text().contains("\"settles\""),
            "a judgement where arrivals are counted records neither"
        );
    }

    /// The turnstile's properties read with its exploration, which ask an
    /// invariant, a step, a leads-to, a recurrence and a possibility of a
    /// search bounded by the most events from outside, and the module
    /// written of them.
    fn turnstile() -> PropertiesModule {
        turnstile_of("turnstile_properties.scxml")
    }

    /// The turnstile's properties `properties` read with its exploration.
    fn turnstile_documents(properties: &str) -> Documents {
        let fixture = |name: &str| {
            Path::new(crate::PACKAGE_DIR)
                .join("tests/fixtures/formal_properties")
                .join(name)
        };
        crate::formal::properties::read(
            &fixture(properties),
            &fixture("turnstile_exploration.scxml"),
            crate::formal::document_model::Reading::default(),
        )
        .expect("the turnstile's documents")
    }

    /// The turnstile's properties `properties` read with its exploration, and
    /// the module written of them.
    fn turnstile_of(properties: &str) -> PropertiesModule {
        crate::formal::properties::write(&turnstile_documents(properties)).expect("a module")
    }

    /// The searches of a judgement of a machine in which each check that
    /// `broken` names fails as it is asked and every other holds, each kept
    /// by what it asked, in the order they began: the graph decides each
    /// check of the states it is given, a run of invariants breaks the first
    /// of them `broken` names, as TLC names it, and a run of a temporal
    /// property breaks it where `broken` names it, as TLC breaks one,
    /// naming none. What it keeps is shared with each share of it
    /// ([`Searches::shared`]), as the runs of one judgement are.
    struct Breaking<'b> {
        broken: &'b [&'b str],
        /// Each search made, as `graph: `, `invariants: ` or `property: `
        /// and the names it was given, in the order they began.
        made: Arc<Mutex<Vec<String>>>,
        /// Each search made, as it is kept in `made`, in the order they
        /// ended, and told as each ends.
        ended: Arc<(Mutex<Vec<String>>, std::sync::Condvar)>,
        /// How many searches each share was asked for, in order.
        shares: Arc<Mutex<Vec<usize>>>,
        /// Where set, the graph of the states ends only once the search of
        /// this temporal property has: a search planned later ends first.
        graph_after: Option<&'b str>,
        /// Where set, the search of this temporal property cannot be made,
        /// as a run whose tool does not start cannot.
        unmade: Option<&'b str>,
    }

    impl<'b> Breaking<'b> {
        fn new(broken: &'b [&'b str]) -> Self {
            Self {
                broken,
                made: Arc::default(),
                ended: Arc::default(),
                shares: Arc::default(),
                graph_after: None,
                unmade: None,
            }
        }

        /// Keep `search` as begun, and give the number of the run it is.
        fn keep(&self, search: String) -> usize {
            let mut made = locked(&self.made);
            made.push(search);
            made.len()
        }

        /// Keep `search` as ended, and tell each search that waits for it.
        fn end(&self, search: String) {
            let (ended, told) = &*self.ended;
            locked(ended).push(search);
            told.notify_all();
        }

        /// What each search of the kind `kind` began with was given, in the
        /// order they began.
        fn of(&self, kind: &str) -> Vec<String> {
            locked(&self.made)
                .iter()
                .filter_map(|made| made.strip_prefix(kind))
                .map(str::to_string)
                .collect()
        }

        /// Each search made, in the order they ended.
        fn ended(&self) -> Vec<String> {
            locked(&self.ended.0).clone()
        }

        /// How many searches each share was asked for, in order.
        fn shares(&self) -> Vec<usize> {
            locked(&self.shares).clone()
        }

        /// What a search of a temporal property is answered, numbered `run`.
        fn answer(&self, run: usize, broken: bool) -> tlc::Answer {
            let (status, output) = if broken {
                (tlc::LIVENESS, said::temporal_violated())
            } else {
                (tlc::HOLDS, said::held(9, 7))
            };
            tlc::Answer {
                run,
                status,
                output,
                graph: None,
            }
        }
    }

    impl Searches for Breaking<'_> {
        fn graph(
            &self,
            predicates: &[&str],
            _: &[Over],
        ) -> Result<Result<Vec<bool>, String>, FormalError> {
            let search = format!("graph: {}", predicates.join(", "));
            self.keep(search.clone());
            if let Some(property) = self.graph_after {
                let awaited = format!("property: {property}");
                let (ended, told) = &*self.ended;
                let (ended, waited) = told
                    .wait_timeout_while(locked(ended), Duration::from_secs(60), |ended| {
                        !ended.contains(&awaited)
                    })
                    .unwrap_or_else(PoisonError::into_inner);
                assert!(
                    !waited.timed_out(),
                    "{awaited} never ended while the graph was searched: {ended:?}"
                );
            }
            self.end(search);
            Ok(Ok(graph_breaking(self.broken, predicates)))
        }

        fn invariants(&self, invariants: &[&str]) -> Result<tlc::Answer, FormalError> {
            let search = format!("invariants: {}", invariants.join(", "));
            let run = self.keep(search.clone());
            let (status, output) = match invariants
                .iter()
                .copied()
                .find(|name| self.broken.contains(name))
            {
                Some(name) => (tlc::SAFETY, said::invariant_violated(name)),
                None => (tlc::HOLDS, said::held(9, 7)),
            };
            self.end(search);
            Ok(tlc::Answer {
                run,
                status,
                output,
                graph: None,
            })
        }

        fn property(&self, property: &str) -> Result<tlc::Answer, FormalError> {
            let search = format!("property: {property}");
            let run = self.keep(search.clone());
            self.end(search);
            if self.unmade == Some(property) {
                return Err(FormalError::ToolUnavailable {
                    tool: "Java".to_string(),
                    detail: format!("{property} could not be run"),
                });
            }
            Ok(self.answer(run, self.broken.contains(&property)))
        }

        fn shared(&self, at_once: NonZeroUsize) -> Self {
            locked(&self.shares).push(at_once.get());
            Self {
                broken: self.broken,
                made: Arc::clone(&self.made),
                ended: Arc::clone(&self.ended),
                shares: Arc::clone(&self.shares),
                graph_after: self.graph_after,
                unmade: self.unmade,
            }
        }
    }

    /// What `searched` found, in its order, as it is read: each check of the
    /// states, and each temporal property by what its run answered, its
    /// status and what TLC printed, and not by the number of its run, which
    /// is the order the runs began in.
    fn read_of(searched: &Searched) -> (Vec<String>, Vec<String>) {
        let states = searched
            .states
            .iter()
            .map(|found| format!("{found:?}"))
            .collect();
        let found = searched
            .found
            .iter()
            .map(|outcome| match outcome {
                Outcome::Holds => "holds".to_string(),
                Outcome::Broken(answer) => format!("broken {}: {}", answer.status, answer.output),
                Outcome::Unanswered(answer) => {
                    format!("unanswered {}: {}", answer.status, answer.output)
                }
                Outcome::Unasked => "unasked".to_string(),
            })
            .collect();
        (states, found)
    }

    /// Search `questions` with `searches`, `at_once` at a time.
    fn searched_by(
        questions: &Questions<'_>,
        searches: &Breaking<'_>,
        at_once: usize,
    ) -> Result<Searched, Unmade> {
        search(
            &questions.states,
            &questions.properties,
            searches,
            NonZeroUsize::new(at_once).expect("at once is not 0"),
        )
    }

    /// docs/adr/0115, D15, "Searches made at once": the searches of a
    /// judgement made two or more at a time are the searches made one at a
    /// time, each made once, and what each found is said at the same place,
    /// in each of the ways the turnstile's checks can be broken. Turns red
    /// if a search is left out or made twice when several are made at once,
    /// if what one found is kept at another's place, or if the searches made
    /// at once are not each given a share of the judge's resources, divided
    /// by how many are made at once and never by more than are planned, while
    /// one at a time each is given the whole.
    #[test]
    fn searches_made_at_once_find_what_one_at_a_time_finds() {
        let written = turnstile();
        let questions = questions(&written);
        let (parts, owns) = parts_and_owns(&written);
        let planned = 1 + questions.properties.len();
        let ways: Vec<Vec<&str>> = vec![
            Vec::new(),
            parts.clone(),
            owns.iter().chain(&parts).copied().collect(),
            vec![MACROSTEPS_END],
        ];
        for broken in &ways {
            let alone = Breaking::new(broken);
            let one_at_a_time = searched_by(&questions, &alone, 1).expect("searched");
            assert_eq!(alone.shares(), Vec::<usize>::new(), "{broken:?}");
            let mut made_alone = locked(&alone.made).clone();
            made_alone.sort_unstable();
            for at_once in [2, planned + 3] {
                let searches = Breaking::new(broken);
                let at_the_same_time =
                    searched_by(&questions, &searches, at_once).expect("searched");
                assert_eq!(
                    read_of(&at_the_same_time),
                    read_of(&one_at_a_time),
                    "{at_once} at once, broken: {broken:?}"
                );
                let mut made = locked(&searches.made).clone();
                made.sort_unstable();
                assert_eq!(made, made_alone, "{at_once} at once, broken: {broken:?}");
                assert_eq!(searches.shares(), [at_once.min(planned)], "{broken:?}");
            }
        }
    }

    /// docs/adr/0115, D15, "Searches made at once": the search planned
    /// first, the graph of the states, made beside the temporal properties
    /// and ending only after the last of them, is still read first, and
    /// each property at its own place, the one violated among them. Turns red
    /// if what the searches found is kept in the order they ended rather
    /// than in the order of the plan, or if the searches are not made at the
    /// same time, which leaves the graph waiting for a property no search
    /// makes.
    #[test]
    fn a_search_planned_first_and_ended_last_is_read_first() {
        let written = turnstile();
        let questions = questions(&written);
        let leads_to = written
            .guarantees
            .iter()
            .find(|guarantee| guarantee.form == "leads-to")
            .expect("the turnstile's leads-to");
        let last = *questions.properties.last().expect("a temporal property");
        let broken = [leads_to.operator.as_str()];
        let alone = Breaking::new(&broken);
        let one_at_a_time = searched_by(&questions, &alone, 1).expect("searched");
        let mut searches = Breaking::new(&broken);
        searches.graph_after = Some(last);
        let reversed = searched_by(&questions, &searches, 2).expect("searched");
        let ended = searches.ended();
        assert!(
            ended
                .last()
                .is_some_and(|search| search.starts_with("graph: ")),
            "the graph did not end last: {ended:?}"
        );
        assert_eq!(read_of(&reversed), read_of(&one_at_a_time));
        for (property, outcome) in questions.properties.iter().zip(&reversed.found) {
            assert_eq!(
                matches!(outcome, Outcome::Broken(_)),
                *property == leads_to.operator,
                "{property}: {outcome:?}"
            );
        }
    }

    /// docs/adr/0115, D15, "Searches made at once": a search that cannot be
    /// made is the answer of the judgement's searches, named, whether they
    /// are made one at a time or at once, and one at a time no search
    /// planned after it is made. Turns red if a search that could not be made
    /// is read as a verdict, if another search is named in its place, or if
    /// the searches go on past it.
    #[test]
    fn a_search_that_cannot_be_made_is_named_and_ends_the_others() {
        let written = turnstile();
        let questions = questions(&written);
        let unmade = questions.properties[0];
        for at_once in [1, 2] {
            let mut searches = Breaking::new(&[]);
            searches.unmade = Some(unmade);
            let failed = match searched_by(&questions, &searches, at_once) {
                Ok(_) => panic!("{at_once} at once: a search that cannot be made was read"),
                Err(failed) => failed,
            };
            assert_eq!(failed.search, format!("the temporal property {unmade}"));
            assert!(
                matches!(&failed.error, FormalError::ToolUnavailable { detail, .. }
                    if detail.contains(unmade)),
                "{:?}",
                failed.error
            );
            if at_once == 1 {
                assert_eq!(searches.of("property: "), [unmade], "{:?}", searches.made);
            }
        }
    }

    /// Turns red if the searches made at once are not each made on a thread
    /// of its own in the steps of the judgement that made them, if what each
    /// made is not kept at its place, or if the first that fails is not the
    /// answer, by its place, with no make started after it one at a time.
    #[test]
    fn what_is_made_at_once_is_kept_at_its_place() {
        let planned: Vec<usize> = (0..12).collect();
        let _step = super::super::progress::step("a judgement".to_string());
        for at_once in [1, 3, 20] {
            let at_once = NonZeroUsize::new(at_once).expect("not 0");
            let made = made_at_once(&planned, at_once, |&at| {
                std::thread::sleep(Duration::from_millis(((12 - at) * 3) as u64));
                Ok::<_, String>((at * 2, super::super::progress::steps_here()))
            })
            .expect("every make answers");
            let expected: Vec<(usize, Vec<String>)> = planned
                .iter()
                .map(|at| (at * 2, vec!["a judgement".to_string()]))
                .collect();
            assert_eq!(made, expected, "{at_once} at once");
            let started = Mutex::new(Vec::new());
            let failed = made_at_once(&planned, at_once, |&at| {
                locked(&started).push(at);
                if at == 4 {
                    Err(format!("{at} failed"))
                } else {
                    Ok(at)
                }
            });
            assert_eq!(
                failed,
                Err((4, "4 failed".to_string())),
                "{at_once} at once"
            );
            if at_once.get() == 1 {
                assert_eq!(*locked(&started), [0, 1, 2, 3, 4]);
            }
        }
    }

    /// A graph of the states of a machine in which each check of `broken`
    /// fails as it is asked and every other holds: what the one run that
    /// writes the graph decides of `names`.
    fn graph_breaking(broken: &[&str], names: &[&str]) -> Vec<bool> {
        names.iter().map(|name| !broken.contains(name)).collect()
    }

    /// Every check of the states, every temporal property and every part of
    /// a guarantee made stronger that the turnstile's judgement asks.
    fn parts_and_owns(written: &PropertiesModule) -> (Vec<&str>, Vec<&str>) {
        let mut parts = Vec::new();
        let mut owns = Vec::new();
        for guarantee in &written.guarantees {
            if matches!(guarantee.judged, Judged::Invariant | Judged::Possible) {
                parts.extend(
                    guarantee
                        .strengthened
                        .iter()
                        .map(|part| part.operator.as_str()),
                );
            }
            if !matches!(
                guarantee.judged,
                Judged::Refinement | Judged::Noninterference
            ) {
                owns.push(guarantee.operator.as_str());
            }
        }
        (parts, owns)
    }

    /// docs/adr/0115, D15, "One search for many checks" and "Each progress
    /// check a search of its own": a document of several guarantees, none of
    /// which is violated, is judged by one run of its states and one run of
    /// each temporal property, though every part of a guarantee made
    /// stronger breaks, as in a document none of whose guarantees is vacuous,
    /// and the search reaches its bound. Turns red if the checks leave out
    /// the bound, a guarantee's own check or one of its parts made stronger,
    /// if a check of the states is not asked as its form asks, if a check of
    /// the states broken is run again, or if a temporal property is checked
    /// by another run than one of its own.
    #[test]
    fn a_document_whose_parts_made_stronger_break_is_one_run_of_its_states() {
        let written = turnstile();
        let questions = questions(&written);
        let (parts, _) = parts_and_owns(&written);
        assert!(parts.len() > 1, "the turnstile's guarantees have parts");
        let mut expected = vec![WITHIN_MOST];
        if written.cuts() {
            expected.push(WITHIN_INTEGER_RANGE);
        }
        let mut properties = vec![MACROSTEPS_END];
        for guarantee in &written.guarantees {
            let over = match guarantee.judged {
                Judged::Invariant => Over::Every,
                Judged::Possible => Over::Possible,
                Judged::Temporal => {
                    properties.push(&guarantee.operator);
                    continue;
                }
                Judged::Refinement | Judged::Noninterference => continue,
            };
            expected.push(&guarantee.operator);
            expected.extend(
                guarantee
                    .strengthened
                    .iter()
                    .map(|part| part.operator.as_str()),
            );
            let at = questions
                .states
                .iter()
                .position(|check| check.name == guarantee.operator);
            let at = at.expect("the guarantee's own check");
            assert_eq!(questions.states[at].over, over, "{}", guarantee.req);
            for stronger in &guarantee.strengthened {
                let part = questions
                    .states
                    .iter()
                    .find(|check| check.name == stronger.operator)
                    .expect("the part's check");
                assert_eq!((part.over, part.while_held), (over, Some(at)));
            }
        }
        let mut asked: Vec<&str> = questions.states.iter().map(|check| check.name).collect();
        asked.sort_unstable();
        expected.sort_unstable();
        assert_eq!(asked, expected);
        assert_eq!(questions.properties, properties);

        let mut broken = parts.clone();
        broken.push(WITHIN_MOST);
        let searches = Breaking::new(&broken);
        let Searched { states, found } = searched_by(&questions, &searches, 1).expect("searched");
        assert_eq!(searches.of("graph: ").len(), 1, "{:?}", searches.made);
        assert_eq!(searches.of("invariants: "), Vec::<String>::new());
        assert_eq!(searches.of("property: "), properties);
        for checks in &questions.guarantees {
            if let Some(at) = checks.state {
                assert!(states[at].holds(), "{}", questions.states[at].name);
            }
        }
        assert!(found.iter().all(Outcome::holds), "{found:?}");
    }

    /// docs/adr/0115, D15, "Each progress check a search of its own": a
    /// document one of whose guarantees of progress is violated, as a
    /// consumer's leads-to was, has every check of its states decided over
    /// the one graph of one run, and each temporal property, every
    /// macrostep ending among them, by one run of its own: the violation is
    /// that property's answer alone, and no check of the states is searched
    /// again for it, by a graph or by a run of invariants. So too where the
    /// property violated is the first asked, every macrostep ending. Turns
    /// red if the temporal properties are checked by a run of several, which
    /// TLC ends at the violation without naming it, if a run is left out
    /// after the one that breaks its property, if a check of the states is
    /// searched again, or if a guarantee decided over the states is said
    /// otherwise than the one graph found it.
    #[test]
    fn a_violated_progress_guarantee_leaves_the_checks_of_the_states_to_the_one_graph() {
        let written = turnstile();
        let questions = questions(&written);
        let leads_to = written
            .guarantees
            .iter()
            .find(|guarantee| guarantee.form == "leads-to")
            .expect("the turnstile's leads-to");
        let holding = Verdict::HoldsOfTheWholeSpace;
        let checked: Vec<&str> = questions.states.iter().map(|check| check.name).collect();
        for violated in [leads_to.operator.as_str(), MACROSTEPS_END] {
            let broken = [violated];
            let searches = Breaking::new(&broken);
            let Searched { states, found } =
                searched_by(&questions, &searches, 1).expect("searched");
            assert_eq!(searches.of("graph: "), [checked.join(", ")], "{violated}");
            assert_eq!(
                searches.of("invariants: "),
                Vec::<String>::new(),
                "{violated}"
            );
            assert_eq!(
                searches.of("property: "),
                questions.properties,
                "{violated}"
            );
            assert_eq!(
                locked(&searches.made).len(),
                1 + questions.properties.len(),
                "{violated}: {:?}",
                searches.made
            );
            for (property, outcome) in questions.properties.iter().zip(&found) {
                if *property == violated {
                    assert!(
                        matches!(outcome, Outcome::Broken(answer) if answer.status == tlc::LIVENESS),
                        "{property}: {outcome:?}"
                    );
                } else {
                    assert!(outcome.holds(), "{property}: {outcome:?}");
                }
            }
            for (guarantee, checks) in written.guarantees.iter().zip(&questions.guarantees) {
                if let Some(at) = checks.state {
                    assert_eq!(
                        state_verdict(&states[at], guarantee.judged, &holding),
                        holding,
                        "{violated}: {}",
                        guarantee.req
                    );
                }
            }
        }
    }

    /// docs/adr/0115, D15, "Vacuity": each guarantee decided over the one
    /// graph of the states, or by the run of its own of a temporal property,
    /// is said what a judge that ran each check alone said of it, in each of
    /// the ways its checks can be broken. Turns red if a part made stronger
    /// is read as holding where it is broken, or as broken where it holds, if
    /// the parts are not read in their order, if a guarantee broken is not
    /// said violated, or if a check of the states is run again.
    #[test]
    fn a_guarantee_decided_over_the_states_is_said_what_it_was_alone() {
        let written = turnstile();
        let holding = Verdict::HoldsOfTheWholeSpace;
        let (parts, owns) = parts_and_owns(&written);
        let first_parts: Vec<&str> = written
            .guarantees
            .iter()
            .filter_map(|guarantee| guarantee.strengthened.first())
            .map(|part| part.operator.as_str())
            .collect();
        let ways: Vec<Vec<&str>> = vec![
            Vec::new(),
            parts.clone(),
            first_parts,
            owns.iter().chain(&parts).copied().collect(),
            owns.iter().skip(1).chain(&parts).copied().collect(),
        ];
        let questions = questions(&written);
        for broken in &ways {
            let held = |operator: &str| !broken.contains(&operator);
            let alone: Vec<String> = written
                .guarantees
                .iter()
                .filter(|guarantee| {
                    !matches!(
                        guarantee.judged,
                        Judged::Refinement | Judged::Noninterference
                    )
                })
                .map(|guarantee| {
                    let verdict = if !held(&guarantee.operator) {
                        Verdict::Violated {
                            run: String::new(),
                            scenario: None,
                        }
                    } else if guarantee.judged == Judged::Temporal {
                        holding.clone()
                    } else {
                        guarantee
                            .strengthened
                            .iter()
                            .find(|stronger| held(&stronger.operator))
                            .map_or_else(
                                || holding.clone(),
                                |stronger| Verdict::Vacuous {
                                    part: stronger.part.clone(),
                                    by: stronger.by,
                                },
                            )
                    };
                    verdict.to_string()
                })
                .collect();

            let searches = Breaking::new(broken);
            let Searched { states, found } =
                searched_by(&questions, &searches, 1).expect("searched");
            assert_eq!(
                searches.of("invariants: "),
                Vec::<String>::new(),
                "broken: {broken:?}"
            );
            let mut decided = Vec::new();
            for (guarantee, checks) in written.guarantees.iter().zip(&questions.guarantees) {
                let verdict = match (checks.state, checks.property) {
                    (Some(at), _) => state_verdict(&states[at], guarantee.judged, &holding),
                    (None, Some(at)) => verdict_of(&found[at], &holding),
                    (None, None) => continue,
                };
                let verdict = match guarantee.judged {
                    Judged::Invariant | Judged::Possible => vacuous_by(
                        verdict,
                        &guarantee.strengthened,
                        guarantee.escape,
                        |part, _| {
                            Ok::<_, std::convert::Infallible>(states[checks.stronger[part]].holds())
                        },
                        |_| panic!("a guarantee decided over the states has no bound to escape by"),
                    )
                    .expect("no part fails"),
                    Judged::Temporal | Judged::Refinement | Judged::Noninterference => verdict,
                };
                decided.push(verdict.to_string());
            }
            assert_eq!(decided, alone, "broken: {broken:?}");
        }
    }

    /// Turns red if a guarantee that does not hold is said vacuous, or if a
    /// part after the first that holds is asked.
    #[test]
    fn a_guarantee_is_vacuous_by_its_first_part_that_holds() {
        let part = |name: &str| Strengthened {
            part: name.to_string(),
            by: false,
            operator: format!("{name}Stronger"),
            from: None,
        };
        let parts = [part("a"), part("b"), part("c")];
        let mut asked = Vec::new();
        let verdict = vacuous_by(
            Verdict::HoldsOfTheWholeSpace,
            &parts,
            None,
            |at, stronger| {
                asked.push(stronger.operator.clone());
                Ok::<_, std::convert::Infallible>(at == 1)
            },
            |_| panic!("a guarantee with no bound to escape by asked whether one decides"),
        )
        .expect("no part fails");
        assert_eq!(asked, ["aStronger", "bStronger"]);
        assert!(
            matches!(&verdict, Verdict::Vacuous { part, by: false } if part == "b"),
            "{verdict:?}"
        );
        let violated = Verdict::Violated {
            run: String::new(),
            scenario: None,
        };
        let verdict = vacuous_by(
            violated,
            &parts,
            Some(crate::formal::properties::BOUND_REACHED),
            |_, _| -> Result<bool, ()> {
                panic!("a part was asked of a guarantee that does not hold")
            },
            |_| panic!("the bound was asked of a guarantee that does not hold"),
        )
        .expect("no part is asked");
        assert!(matches!(verdict, Verdict::Violated { .. }));
    }

    /// The parts of a progress guarantee as the module states them where a
    /// bound may decide a behaviour: an `<sce:recurs>` judged under an
    /// assumption that an event keeps coming, within at most one of them.
    fn recurring_parts() -> [Strengthened; 1] {
        [Strengthened {
            part: "sent('#gate', 'gate.checked')".to_string(),
            by: false,
            operator: "Guarantee1Stronger1".to_string(),
            from: None,
        }]
    }

    /// What a progress guarantee that holds within the bound is said to show.
    fn within_one() -> Verdict {
        Verdict::HoldsWithin {
            bounds: vec!["the most events from outside (1)".to_string()],
        }
    }

    /// docs/adr/0115, D15, the amendment of 2026-12-20: a guarantee of
    /// progress whose part made stronger is broken by a fair behaviour no
    /// bound decides holds as it was judged, and the bound is not asked,
    /// since the broken part already shows such a behaviour. Turns red if a
    /// guarantee whose part plays a role is said vacuous, or not judged
    /// within its bound, or if the bound is asked of it.
    #[test]
    fn a_recurring_guarantee_whose_part_is_observed_is_not_vacuous() {
        let parts = recurring_parts();
        let verdict = vacuous_by(
            within_one(),
            &parts,
            Some(crate::formal::properties::BOUND_REACHED),
            |_, _| Ok::<_, std::convert::Infallible>(false),
            |_| panic!("the bound was asked of a guarantee a part of which is broken"),
        )
        .expect("no part fails");
        assert_eq!(verdict, within_one());
        assert_eq!(
            verdict.to_string(),
            "holds within: the most events from outside (1) reached"
        );
    }

    /// docs/adr/0115, D15, the amendment of 2026-12-20: where every fair
    /// behaviour ends where the bound decides it, a part made stronger holds
    /// because no behaviour is left to break it, and the guarantee is said
    /// neither vacuous nor holding but decided by the bound, the bound named
    /// and how to judge it. Turns red if such a guarantee is said vacuous or
    /// held, if its bound is dropped, if the bound is asked of another
    /// operator than the escape the module writes, or if it is not counted
    /// among what makes a judgement `formal/verdict`.
    #[test]
    fn a_guarantee_the_bound_decides_in_every_run_is_not_judged_within_it() {
        let parts = recurring_parts();
        let mut asked = Vec::new();
        let verdict = vacuous_by(
            within_one(),
            &parts,
            Some(crate::formal::properties::BOUND_REACHED),
            |_, _| Ok::<_, std::convert::Infallible>(true),
            |escape| {
                asked.push(escape.to_string());
                Ok(Ok(true))
            },
        )
        .expect("no part fails");
        assert_eq!(asked, ["BoundReached"]);
        assert_eq!(
            verdict,
            Verdict::DecidedByBound {
                bounds: vec!["the most events from outside (1)".to_string()],
            }
        );
        assert!(!verdict.holds());
        assert_eq!(
            verdict.to_string(),
            "not judged within this bound: the bound decides every fair run: the most events \
             from outside (1) reached; raise the bound, or, where an event is assumed to keep \
             coming, judge it where the environment waits for the machine to settle \
             (<sce:arrival when=\"settled\"/>), which counts no arrival"
        );
        let judged = judgement(vec![("BELL-1", "recurs", verdict)]);
        assert_eq!(schema_errors(&judged.to_text()), Vec::<String>::new());
        match judged.failure("p.scxml") {
            Some(FormalError::Verdict { failures, .. }) => assert_eq!(
                failures,
                [format!(
                    "BELL-1 (<sce:recurs>): {}",
                    judged.verdicts[0].verdict
                )]
            ),
            other => panic!("formal/verdict, and not {other:?}"),
        }

        // Where it was not answered whether the bound decides every fair
        // behaviour, nothing is said of the part.
        let unanswered = vacuous_by(
            within_one(),
            &parts,
            Some(crate::formal::properties::BOUND_REACHED),
            |_, _| Ok::<_, std::convert::Infallible>(true),
            |_| Ok(Err("TLC ran out of memory".to_string())),
        )
        .expect("no part fails");
        assert_eq!(
            unanswered,
            Verdict::NotJudged {
                why: "it holds though `sent('#gate', 'gate.checked')` is replaced by false, and \
                      whether the bound decides every fair run (BoundReached) was not answered: \
                      TLC ran out of memory"
                    .to_string(),
            }
        );
    }

    /// docs/adr/0115, D15, the amendment of 2026-12-20: a guarantee whose
    /// part made stronger holds of every fair behaviour no bound decides,
    /// where some is not decided, is vacuous as before, as one of a search
    /// with no bound is. Turns red if a vacuous guarantee is said to hold or
    /// to be decided by its bound, or if the run of the escape is read the
    /// wrong way.
    #[test]
    fn a_vacuous_guarantee_is_still_said_vacuous() {
        let parts = recurring_parts();
        let vacuous = Verdict::Vacuous {
            part: "sent('#gate', 'gate.checked')".to_string(),
            by: false,
        };
        let verdict = vacuous_by(
            within_one(),
            &parts,
            Some(crate::formal::properties::BOUND_REACHED),
            |_, _| Ok::<_, std::convert::Infallible>(true),
            |_| Ok(Ok(false)),
        )
        .expect("no part fails");
        assert_eq!(verdict, vacuous);
        let unbounded = vacuous_by(
            Verdict::HoldsOfTheWholeSpace,
            &parts,
            None,
            |_, _| Ok::<_, std::convert::Infallible>(true),
            |_| panic!("the bound was asked of a guarantee with none to escape by"),
        )
        .expect("no part fails");
        assert_eq!(unbounded, vacuous);

        // The run of the escape alone: holding, it decides every fair
        // behaviour; broken, one is left; any other answer is none.
        assert_eq!(every_run_decided(&within_one()), Ok(true));
        assert_eq!(every_run_decided(&Verdict::HoldsOfTheWholeSpace), Ok(true));
        let broken = Verdict::Violated {
            run: String::new(),
            scenario: None,
        };
        assert_eq!(every_run_decided(&broken), Ok(false));
        assert_eq!(
            every_run_decided(&Verdict::NotJudged {
                why: "the search was stopped".to_string(),
            }),
            Err("the search was stopped".to_string())
        );
    }

    /// Turns red if the account of a violation is not headed by the run that
    /// found it and what it broke, or a check that holds is.
    #[test]
    fn a_broken_check_is_headed_by_its_run() {
        let answer = tlc::Answer {
            run: 4,
            status: tlc::SAFETY,
            output: "Error: Invariant Guarantee2 is violated.\n".to_string(),
            graph: None,
        };
        assert_eq!(
            broken_head(&Outcome::Broken(answer), "Guarantee2 (REQ-4)").as_deref(),
            Some("formal: TLC run 4: Guarantee2 (REQ-4) is violated")
        );
        assert_eq!(broken_head(&Outcome::Holds, "Guarantee2 (REQ-4)"), None);
    }

    /// docs/adr/0115, D15, "One search for many checks": what the one graph
    /// of the states decides of each check is what a run of TLC that makes
    /// that check alone decides, on the turnstile's guarantees that hold, on
    /// those broken on purpose and on those that are vacuous. Turns red if a
    /// predicate the graph carries is read from another's variable, if an
    /// invariant is decided otherwise than in every state, or if `AG EF` of
    /// a predicate decided over the graph of every predicate differs from
    /// its graph alone.
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn the_graph_of_the_states_decides_each_check_as_tlc_does() {
        let admitted = tlc::Admitted::pinned(&toolchain::pinned(), semantics_extend_apalache())
            .expect("the pinned TLC: sce-codegen formal install");
        let resources = tlc::Resources {
            workers: std::num::NonZeroUsize::MIN,
            memory: tlc::Memory::of_total(4096),
        };
        for properties in [
            "turnstile_properties.scxml",
            "turnstile_broken_properties.scxml",
            "turnstile_vacuous_properties.scxml",
        ] {
            let written = turnstile_of(properties);
            let stage = WorkDir::new("properties").expect("a working directory");
            stage_modules(stage.path(), &written).expect("the modules are staged");
            let runner = Runner {
                tools: admitted.tools(),
                sources: stage.path(),
                written: &written,
                resources,
                stored: None,
            };
            let questions = questions(&written);
            let (names, over) = states::asked(&questions.states);
            let decided = runner
                .graph(&names, &over)
                .expect("the run is made")
                .expect("the graph is read");
            for (check, decided) in questions.states.iter().zip(decided) {
                let alone = match check.over {
                    Over::Every => {
                        let answer = runner
                            .run(Spec::Safe, Check::Invariant(check.name))
                            .expect("the run is made");
                        assert!(
                            [tlc::HOLDS, tlc::SAFETY].contains(&answer.status),
                            "{properties}: {}: {}",
                            check.name,
                            answer.output
                        );
                        answer.status == tlc::HOLDS
                    }
                    Over::Possible | Over::PossibleFrom(_) => runner
                        .possible(check.name, check.from)
                        .expect("the run is made")
                        .expect("the graph is read"),
                };
                assert_eq!(decided, alone, "{properties}: {}", check.name);
            }
        }
    }

    /// docs/adr/0115, D15, "One search for many checks" and "Each progress
    /// check a search of its own": the judgement of each of the turnstile's
    /// properties documents says of every guarantee, and of every macrostep
    /// ending, what a run of TLC that makes that check alone says, a
    /// violation with the same account and scenario: an invariant the one
    /// graph decided is what the run of it alone answers, one the graph found
    /// broken shows the behaviour of that run, and each temporal property is
    /// a run of its own. A guarantee judged vacuous holds alone, and so does
    /// the part made stronger it is vacuous by. Turns red if a verdict
    /// decided over the graph differs from TLC's of its check alone, if a
    /// violation shows another run than TLC's of its check alone, or if a
    /// temporal property is answered otherwise than by its run alone. The
    /// gate formal-models runs it by name with `--ignored`, where the pinned
    /// tools are (`ignored_tests` in its registry entry).
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn each_verdict_of_a_judgement_is_tlcs_of_its_check_alone() {
        let admitted = tlc::Admitted::pinned(&toolchain::pinned(), semantics_extend_apalache())
            .expect("the pinned TLC: sce-codegen formal install");
        let resources = tlc::Resources {
            workers: std::num::NonZeroUsize::MIN,
            memory: tlc::Memory::of_total(4096),
        };
        for properties in [
            "turnstile_properties.scxml",
            "turnstile_broken_properties.scxml",
            "turnstile_vacuous_properties.scxml",
        ] {
            let documents = turnstile_documents(properties);
            let written = crate::formal::properties::write(&documents).expect("a module");
            let mut out = |_: &str| {};
            let mut detail = |_: &str| {};
            let judged = judge_written(
                WRITER,
                &documents,
                &written,
                resources,
                Asked::default(),
                &mut Report {
                    out: &mut out,
                    detail: &mut detail,
                },
            )
            .expect("the judgement is made");
            let stage = WorkDir::new("properties").expect("a working directory");
            stage_modules(stage.path(), &written).expect("the modules are staged");
            let runner = Runner {
                tools: admitted.tools(),
                sources: stage.path(),
                written: &written,
                resources,
                stored: None,
            };
            let questions = questions(&written);
            let states = runner.states(&questions.states).expect("the run is made");
            let holding = runner.bounds_of(&questions.bounds, &states).holding;
            let ends = runner.property(MACROSTEPS_END).expect("the run is made");
            assert_eq!(
                judged.macrosteps,
                runner.read_scenario(classify(&ends, tlc::LIVENESS, &holding), &ends.output),
                "{properties}: every macrostep ends"
            );
            assert_eq!(
                judged.verdicts.len(),
                written.guarantees.len(),
                "{properties}"
            );
            for (guarantee, verdict) in written.guarantees.iter().zip(&judged.verdicts) {
                let (alone, _) = runner
                    .alone(
                        guarantee.judged,
                        &guarantee.operator,
                        guarantee.from.as_deref(),
                        &holding,
                        true,
                    )
                    .expect("the run is made");
                match &verdict.verdict {
                    Verdict::Vacuous { part, .. } => {
                        assert!(alone.holds(), "{properties}: {}: {alone:?}", guarantee.req);
                        let stronger = guarantee
                            .strengthened
                            .iter()
                            .find(|stronger| &stronger.part == part)
                            .expect("the part made stronger");
                        let (stronger_alone, _) = runner
                            .alone(
                                guarantee.judged,
                                &stronger.operator,
                                stronger.from.as_deref(),
                                &holding,
                                false,
                            )
                            .expect("the run is made");
                        assert!(
                            stronger_alone.holds(),
                            "{properties}: {} made stronger at {part}: {stronger_alone:?}",
                            guarantee.req
                        );
                    }
                    other => assert_eq!(other, &alone, "{properties}: {}", guarantee.req),
                }
            }
        }
    }

    /// Write `line` to the standard error under `heading` as it comes, past
    /// the test harness's capture, which shows nothing of a test stopped at a
    /// deadline.
    fn shown(heading: &str, line: &str) {
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), "{heading}: {line}");
    }

    /// The module `text` with `TimeGoesOn` as it was written before the
    /// amendment of 2026-12-14 to docs/adr/0115: the environment strongly
    /// fair to each send pending by its mark, one conjunct by mark.
    fn owed_by_mark(text: &str) -> String {
        let from = text.find("\nTimeGoesOn ==\n").expect("TimeGoesOn") + 1;
        let to = from + text[from..].find("\n\n").expect("its end");
        format!(
            "{}PDueMarked(n) ==\n    \\E i \\in 1..DelayedCapacity : \
             i <= delayed.len /\\ DelayedAt(delayed, i).mark = n /\\ PDue(i)\n\n\
             PMarkHeld(n) ==\n    \\E i \\in 1..DelayedCapacity : \
             i <= delayed.len /\\ DelayedAt(delayed, i).mark = n\n\n\
             TimeGoesOn ==\n    \\A n \\in 1..(2 * DelayedCapacity) :\n        \
             []<>(~PMarkHeld(n)) \\/ <>[](~ENABLED <<PDueMarked(n)>>_pvars){}",
            &text[..from],
            &text[to..]
        )
    }

    /// What the judgement of `written` says, line by line, as the judge
    /// reports it: every macrostep ending, the machine settling again, its
    /// capacities, the assumptions not discharged and each property's
    /// verdict, vacuity among them. Each line the judge says as it judges,
    /// and the time the judgement took, are [`shown`] under `heading`, so a
    /// run stopped at a deadline still shows how far it got.
    fn said_of(
        documents: &Documents,
        written: &PropertiesModule,
        resources: tlc::Resources,
        heading: &str,
    ) -> Vec<String> {
        shown(heading, "judging");
        let started = std::time::Instant::now();
        let mut progress = |line: &str| shown(heading, line);
        let mut runs = |_: &str| {};
        let judged = judge_written(
            WRITER,
            documents,
            written,
            resources,
            Asked::default(),
            &mut Report {
                out: &mut progress,
                detail: &mut runs,
            },
        )
        .unwrap_or_else(|error| panic!("{}: {error:?}", written.module));
        shown(
            heading,
            &format!("judged in {:.1} s", started.elapsed().as_secs_f64()),
        );
        let mut lines = Vec::new();
        {
            let mut out = |line: &str| lines.push(line.to_string());
            let mut detail = |_: &str| {};
            report(
                &judged,
                &mut Report {
                    out: &mut out,
                    detail: &mut detail,
                },
            );
        }
        lines
    }

    /// docs/adr/0115, D15, the amendment of 2026-12-14: the environment
    /// strongly fair to the first send pending of each kind is the
    /// environment strongly fair to each send by its mark, the form it
    /// replaces. The machine of `properties`, which makes a send with a
    /// delay and composes no child, judged under `exploration`, one the gate
    /// formal-models judges it by, is said the same under either form: every
    /// macrostep ending, the machine settling again, and each property's
    /// verdict, a vacuous one, a violated one and a refinement among them.
    /// Turns red if the form by kind admits a behaviour the form by mark
    /// rules out, or rules out one it admits, wherever a verdict reads it.
    ///
    /// Each is judged with `peak` slots for its delayed sends, the most the
    /// machine holds pending at once under the exploration, which the test
    /// of each pair declares with its reason. The marks of the form by mark
    /// at its peak are every mark a send of the search can take, which is
    /// what the two forms are compared over; a slot more adds only marks no
    /// send takes, and two conjuncts of strong fairness, each of which
    /// doubles the normal form TLC checks a temporal property by
    /// (2^(2 * slots) disjuncts). A peak declared too low is refused by
    /// name: a run that passes the slots is refused (`overflowed`), and the
    /// judgement with it.
    ///
    /// Every pair of the fixture whose machine makes a send with a delay was
    /// judged so once, as the evidence of the change (docs/adr/0115, D15,
    /// "Held to the form by mark", its table). The tests that follow are the
    /// gate's oracle against the writer by kind drifting from the meaning by
    /// mark, one of each shape the form by kind has to get right: the most
    /// marks (`pulse`, 3 slots), a clock, whose sends of each queue are of
    /// two kinds (`watch_unarmed`), a refinement (`turnstile_unpaid_refines`)
    /// and a send that fails to be made (`timer_errors`).
    ///
    /// TLC is given every processor the test may run on, whose workers check
    /// the disjuncts of the normal form at once, and each form's lines and
    /// time are [`shown`] before the two are compared. The gate
    /// formal-models runs each test by name with `--ignored`, where the
    /// pinned tools are (`ignored_tests` in its registry entry).
    fn owed_alike(properties: &str, exploration: &str, peak: usize) {
        let resources = tlc::Resources {
            workers: tlc::available_workers(),
            memory: tlc::Memory::of_total(4096),
        };
        let fixture = |name: &str| {
            Path::new(crate::PACKAGE_DIR)
                .join("tests/fixtures/formal_properties")
                .join(name)
        };
        let documents = crate::formal::properties::read(
            &fixture(properties),
            &fixture(exploration),
            crate::formal::document_model::Reading::default(),
        )
        .expect("the fixture's documents");
        let mut by_kind = crate::formal::properties::write(&documents).expect("a module");
        assert!(by_kind.machine.tables.delays, "{properties}");
        assert!(by_kind.children.is_empty(), "{properties}");
        by_kind.machine.tables.capacities.delayed.slots = peak;
        let mut by_mark = by_kind.clone();
        by_mark.text = owed_by_mark(&by_kind.text);
        assert!(by_mark.text.contains("PMarkHeld(n)"), "{}", by_mark.text);
        let heading =
            |form: &str| format!("{properties} under {exploration}, {peak} slots, {form}");
        let kind = said_of(&documents, &by_kind, resources, &heading("by kind"));
        let mark = said_of(&documents, &by_mark, resources, &heading("by mark"));
        assert_eq!(kind, mark, "{properties} under {exploration}");
    }

    /// Peak 3: the entry of `beating` arms `beat`, `deadline` and `ghost`
    /// before it cancels `ghost`.
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn owed_by_kind_as_by_mark_pulse() {
        owed_alike("pulse_properties.scxml", "pulse_exploration.scxml", 3);
    }

    /// Peak 1: `grace` is armed as `watching` is entered and cancelled
    /// before it is armed again, and `closed`, which may keep it, is left
    /// only by it; the feature `unarmed` may enter `watching` with no send.
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn owed_by_kind_as_by_mark_watch_unarmed() {
        owed_alike(
            "watch_properties.scxml",
            "watch_unarmed_exploration.scxml",
            1,
        );
    }

    /// Peak 2: `turnstile_unpaid.scxml` arms its `relock` as the turnstile
    /// does, and its exploration gives four events from outside as the
    /// turnstile's does.
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn owed_by_kind_as_by_mark_turnstile_unpaid_refines() {
        owed_alike(
            "turnstile_unpaid_refines_properties.scxml",
            "turnstile_unpaid_exploration.scxml",
            2,
        );
    }

    /// Peak 1: `arming` arms `early` or fails to, and is left for `keeping`
    /// only by the failure; `keeping` arms `kept` alone.
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn owed_by_kind_as_by_mark_timer_errors() {
        owed_alike(
            "timer_errors_properties.scxml",
            "timer_errors_exploration.scxml",
            1,
        );
    }

    /// Turns red if a judgement of the modules alone leaves out a root a run
    /// of the judge names: the properties module, or the module that carries
    /// every check of the states the one graph decides, staged for its run
    /// alone beside the modules every run reads, as
    /// `super::models::decided_over_graph` stages it.
    #[test]
    fn the_modules_read_alone_are_the_roots_the_runs_name() {
        let written = turnstile();
        let names: Vec<&str> = questions(&written)
            .states
            .iter()
            .map(|check| check.name)
            .collect();
        assert!(
            names.len() > 1,
            "the turnstile asks several checks of its states"
        );

        let sources = Path::new("staged");
        let read = roots(sources, &written, "`m`: ");
        assert_eq!(read.len(), 2);
        assert!(read.iter().all(|root| root.sources == sources));
        assert_eq!(read[0].module, written.module);
        assert!(read[0].beside.is_empty());
        assert_eq!(read[0].shown, format!("`m`: {}.tla", written.module));
        let carried = format!("{}Possible", written.module);
        assert_eq!(read[1].module, carried);
        assert_eq!(
            read[1].shown,
            format!("`m`: {carried}.tla over {}", names.join(", "))
        );
        assert_eq!(
            read[1].beside,
            [(format!("{carried}.tla"), written.carrying_module(&names).1)]
        );
        assert!(
            read[1].beside[0]
                .1
                .contains(&format!("EXTENDS {}\n", written.module)),
            "{}",
            read[1].beside[0].1
        );
    }

    /// docs/adr/0115, D15, "Labelled by the step": the module the judge
    /// writes for the one graph of a properties module's states labels each
    /// state by a variable for each check, the check of the state's values,
    /// and no `ALIAS`: every prime in it applies to a variable, so no check
    /// is evaluated under one, where TLC keeps no value it evaluates and a
    /// check that reads the semantics costs a power of how deep they nest.
    /// The next values are bound before the instance is given them, since
    /// SANY refuses an instance's parameter that stands for a variable a
    /// primed expression (the formal-parse gate reads this module of the
    /// turnstile). Turns red if `models::carrying` primes a check or the
    /// instance it is read by (`(P)'`), gives the instance a primed value,
    /// names an alias, leaves a variable of the module's state out of the
    /// values a label is given, or gives a label anything but its check, in
    /// the state and in the next.
    #[test]
    fn the_module_of_the_graph_primes_no_check_of_the_states() {
        let written = turnstile();
        let names: Vec<&str> = questions(&written)
            .states
            .iter()
            .map(|check| check.name)
            .collect();
        assert!(
            names.len() > 1,
            "the turnstile asks several checks of its states"
        );
        let (_, text) = written.carrying_module(&names);
        assert!(!text.contains("ALIAS"), "an alias in\n{text}");
        let modules = written.modules();
        let variables = crate::formal::models::variables_of(
            &written.module,
            modules
                .iter()
                .map(|(module, text)| (module.as_str(), *text)),
        );
        assert!(
            ["active", "phase", "taking", "obs"]
                .iter()
                .all(|v| variables.iter().any(|w| w == v)),
            "the variables of the machine and of its properties: {variables:?}"
        );
        let labels: Vec<String> = (1..=names.len())
            .map(|n| format!("sce_holds_{n}"))
            .collect();
        let primed = regex::Regex::new(r"([A-Za-z0-9_]*)(\)?)'").expect("a valid expression");
        for found in primed.captures_iter(&text) {
            let name = &found[1];
            assert!(
                found[2].is_empty()
                    && (variables.iter().any(|v| v == name) || labels.iter().any(|l| l == name)),
                "a prime of what is no variable: {}\n{text}",
                &found[0]
            );
        }
        let now = format!("PossibleAt({})", variables.join(", "));
        let binding: Vec<String> = variables
            .iter()
            .enumerate()
            .map(|(at, v)| format!("sce_next_{} \\in {{{v}'}}", at + 1))
            .collect();
        let binding = format!("\n    /\\ \\E {} :\n", binding.join(", "));
        assert!(text.contains(&binding), "{binding} in\n{text}");
        let after: Vec<String> = (1..=variables.len())
            .map(|n| format!("sce_next_{n}"))
            .collect();
        let after = format!("PossibleAt({})", after.join(", "));
        for (label, name) in labels.iter().zip(&names) {
            let given: Vec<&str> = text
                .lines()
                .filter(|line| line.ends_with(&format!("!{name}")))
                .collect();
            assert_eq!(
                given,
                [
                    format!("    /\\ {label} = {now}!{name}"),
                    format!("        /\\ {label}' = {after}!{name}"),
                ],
                "{text}"
            );
        }
        assert!(
            text.contains("\nPossibleSpec == PossibleInit /\\ [][PossibleNext]_<<pvars, "),
            "{text}"
        );
    }
}
