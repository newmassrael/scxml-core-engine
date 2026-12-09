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
//! | *not judged* | the search did not answer, or a bound cut what it would decide |
//!
//! A bound is not an assumption: a behaviour that ends where a bound refuses
//! its next step is neither proof nor violation of a progress property, so
//! each progress guarantee is written so that such a behaviour cannot break it
//! ([`super::properties`]), and one that holds so holds within the bound.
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

use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::document_flat::NO_OVERFLOW;
use super::document_model::{DocumentModel, ModelTables, SEMANTICS_MODULES};
use super::models::{read_roots, semantics_extend_apalache, ParseRoot, Parsed, Report};
use super::properties::{
    Check, Documents, Guarantee, Judged, PropertiesModule, Spec, Strengthened, COPIES_NO_OVERFLOW,
    HAND_OFF_BOUND, INTEGER_RANGE, MACROSTEPS_END, SENT_COUNTS_UNHELD, SETTLES_AGAIN,
    WITHIN_HAND_OFFS, WITHIN_INTEGER_RANGE, WITHIN_MOST,
};
use super::{behaviour, coverage, tlc, toolchain, FormalError, WorkDir};
use crate::run_trace::{Fired, RunTrace};
use together::{Checked, Outcome, Planned};

pub mod composition;
pub mod deployment;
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
/// exploration, and of the judge (the pinned TLC and Java runtime, this
/// generator's sources and the semantics it writes models against).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Digests {
    pub machine: String,
    pub properties: String,
    pub exploration: String,
    pub tool: String,
}

impl Digests {
    /// The digests of `documents`, judged by this judge.
    pub fn of(documents: &Documents) -> Self {
        let documents = super::paths::Digests::of(documents);
        Self {
            machine: documents.machine,
            properties: documents.properties,
            exploration: documents.exploration,
            tool: tool_digest(),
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

/// The digest of this judge: the pinned TLC and the Java runtime it runs on,
/// the sources of this generator, which writes the models, and the modules of
/// the semantics they extend.
pub fn tool_digest() -> String {
    let pins = toolchain::pinned();
    let mut parts: Vec<&[u8]> = Vec::new();
    parts.extend_from_slice(&[
        b"tlc",
        pins.tlc.sha256.as_bytes(),
        b"java",
        pins.java.sha256.as_bytes(),
        b"sce-codegen",
        crate::GENERATOR_SOURCE_DIGEST.as_bytes(),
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
    /// ([`crate::GENERATOR_SOURCE_DIGEST`]), or `unavailable` on a build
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

/// Each guarantee among `verdicts` that is violated or not judged, as the
/// line it is reported on: what makes a judgement `formal/verdict`.
fn unheld(verdicts: &[PropertyVerdict]) -> Vec<String> {
    verdicts
        .iter()
        .filter(|verdict| {
            matches!(
                verdict.verdict,
                Verdict::Violated { .. } | Verdict::NotJudged { .. }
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Asked {
    /// Alter the machine in each way of the closed list and judge the
    /// guarantees that held over each (docs/adr/0115, D15).
    pub coverage: bool,
}

/// Judge every guarantee of `documents` with the pinned TLC, `resources`
/// the processors and memory each run is given, and write what each is said
/// to be.
pub fn judge(
    documents: &Documents,
    resources: tlc::Resources,
    asked: Asked,
    report_to: &mut Report<'_>,
) -> Result<Judgement, FormalError> {
    let written = super::properties::write(documents)?;
    judge_written(documents, &written, resources, asked, report_to)
}

/// [`judge`] over the module `written` of `documents`' properties, which a
/// judgement that read the module first gives.
///
/// Every check of the state graph is made by as few runs as TLC's answers
/// allow (docs/adr/0115, D15, "One search for many checks"): `AG EF` of every
/// `<sce:possible>` and of each of its parts made stronger over the one graph
/// of a run of its own, then every invariant and every temporal property
/// together ([`together::settle`]). A part of a temporal guarantee made
/// stronger, which a guarantee that holds is expected to break, is run alone
/// once its guarantee holds: TLC names no temporal property it finds broken.
fn judge_written(
    documents: &Documents,
    written: &PropertiesModule,
    resources: tlc::Resources,
    asked: Asked,
    report_to: &mut Report<'_>,
) -> Result<Judgement, FormalError> {
    // A document's model reads Appendix D, whose values are the pinned
    // Apalache's (docs/adr/0156, D17), so TLC is given its standard modules.
    let admitted = tlc::Admitted::pinned(&toolchain::pinned(), semantics_extend_apalache())?;
    let tools = admitted.tools();
    let stage = WorkDir::new("properties")?;
    stage_modules(stage.path(), written)?;
    let runner = Runner {
        tools,
        sources: stage.path(),
        written,
        resources,
    };

    // docs/adr/0115, D16: the invariants of the machine's own state are
    // judged as guarantees are, after them.
    let properties: Vec<&Guarantee> = written
        .guarantees
        .iter()
        .chain(&written.invariants)
        .collect();
    let decided = runner.possibles(&properties, true)?;
    let witnessed: Vec<bool> = decided
        .iter()
        .map(|decided| {
            decided
                .as_ref()
                .is_some_and(|decided| matches!(decided.possible, Ok(true)))
        })
        .collect();
    let questions = questions(written, &witnessed);
    let found = runner.settle(&questions.plan)?;
    let bounds = runner.bounds_of(&questions.bounds, &found);
    let holding = &bounds.holding;

    let macrosteps = runner.said(
        &found[questions.macrosteps],
        Checked::Property(MACROSTEPS_END),
        holding,
    );
    (report_to.out)(&format!("{MACROSTEPS_LINE}: {macrosteps}"));
    // docs/adr/0115, D15: under the environment that waits, the machine
    // settles again, judged with the interpreter's weak fairness.
    let settles = questions.settles.map(|at| {
        let verdict = runner.said(&found[at], Checked::Property(SETTLES_AGAIN), holding);
        (verdict, broken_head(&found[at], SETTLES_AGAIN))
    });
    let capacities = bounds
        .kept
        .clone()
        .map(|verdict| (verdict, bounds.kept_head.clone()));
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
    // apart; its checks follow theirs in the plan.
    let mut judge_one = |at: usize, property: &Guarantee| -> Result<PropertyVerdict, FormalError> {
        let checks = &questions.guarantees[at];
        let what = format!("{} ({})", property.operator, property.req);
        let (verdict, head) = if let Some(own) = checks.own {
            let checked = questions.plan[own].checked;
            (
                runner.said(&found[own], checked, holding),
                broken_head(&found[own], &what),
            )
        } else if let Some(decided) = &decided[at] {
            (possible_verdict(decided.possible.clone(), holding), None)
        } else {
            let (verdict, run) =
                runner.alone(property.judged, &property.operator, holding, true)?;
            (
                verdict,
                run.map(|run| super::progress::violation_head(run, &what)),
            )
        };
        let mut verdict = vacuous_by(
            verdict,
            &property.strengthened,
            |part, stronger| -> Result<bool, FormalError> {
                Ok(match property.judged {
                    Judged::Invariant => found[checks.stronger[part]].holds(),
                    Judged::Possible => decided[at]
                        .as_ref()
                        .is_some_and(|decided| matches!(decided.stronger[part], Ok(true))),
                    Judged::Temporal | Judged::Refinement => runner
                        .alone(property.judged, &stronger.operator, holding, false)?
                        .0
                        .holds(),
                })
            },
        )?;
        let mut witness = None;
        if let (true, Some(place)) = (verdict.holds(), checks.witness) {
            match runner.witness_of(&found[place]) {
                Ok(run) => witness = Some(Box::new(run)),
                Err(why) => verdict = Verdict::NotJudged { why },
            }
        }
        let judged = PropertyVerdict {
            req: property.req.clone(),
            form: property.form.to_string(),
            verdict,
            witness,
        };
        (report_to.out)(&judged.to_string());
        show_violation(report_to, &judged.verdict, head.as_deref());
        Ok(judged)
    };
    let mut verdicts = Vec::with_capacity(written.guarantees.len());
    for (at, guarantee) in written.guarantees.iter().enumerate() {
        let _step = super::progress::step(format!(
            "guarantee {} of {}, {}",
            at + 1,
            written.guarantees.len(),
            guarantee.req
        ));
        verdicts.push(judge_one(at, guarantee)?);
    }
    let mut invariants = Vec::with_capacity(written.invariants.len());
    for (at, invariant) in written.invariants.iter().enumerate() {
        let _step = super::progress::step(format!(
            "invariant {} of {}, {}",
            at + 1,
            written.invariants.len(),
            invariant.req
        ));
        invariants.push(judge_one(written.guarantees.len() + at, invariant)?);
    }

    let coverage = if asked.coverage {
        let judged: Vec<PropertyVerdict> = verdicts.iter().chain(&invariants).cloned().collect();
        let coverage = judge_coverage(documents, written, &judged, tools, resources)?;
        report_coverage(&coverage, report_to);
        Some(coverage)
    } else {
        None
    };

    Ok(Judgement {
        record: RECORD.to_string(),
        v: VERSION,
        generator: crate::GENERATOR_SOURCE_DIGEST.to_string(),
        digests: Digests::of(documents),
        macrosteps,
        settles: settles.map(|(verdict, _)| verdict),
        capacities: bounds.kept,
        not_discharged: written.assumptions.clone(),
        verdicts,
        invariants,
        coverage,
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
    let admitted = tlc::Admitted::pinned(&toolchain::pinned(), semantics_extend_apalache())?;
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
/// module that carries the condition of every `<sce:possible>` and of each
/// of its parts made stronger ([`PropertiesModule::possibles_module`]),
/// staged for its run alone. `of` begins each one's line.
pub(super) fn roots<'a>(
    sources: &'a Path,
    written: &PropertiesModule,
    of: &str,
) -> Vec<ParseRoot<'a>> {
    let properties: Vec<&Guarantee> = written
        .guarantees
        .iter()
        .chain(&written.invariants)
        .collect();
    roots_over(
        sources,
        &written.module,
        &properties,
        |predicates| written.possibles_module(predicates),
        of,
    )
}

/// The root of each run over `module`, staged in `sources`, that judges
/// `guarantees`: `module` itself, and, where any is a `<sce:possible>`, the
/// module `possibles` writes of every predicate the one graph of them all
/// decides, each one's own and each of its parts made stronger
/// ([`possible_predicates`]), staged for its run alone, as
/// [`super::models::possible_over_each`] stages it. `of` begins each one's
/// line.
pub(super) fn roots_over<'a>(
    sources: &'a Path,
    module: &str,
    guarantees: &[&Guarantee],
    possibles: impl FnOnce(&[&str]) -> (String, String),
    of: &str,
) -> Vec<ParseRoot<'a>> {
    let mut roots = vec![ParseRoot {
        sources,
        module: module.to_string(),
        beside: Vec::new(),
        shown: format!("{of}{module}.tla"),
    }];
    let predicates = possible_predicates(guarantees, true);
    if !predicates.is_empty() {
        let (name, text) = possibles(&predicates);
        roots.push(ParseRoot {
            sources,
            beside: vec![(format!("{name}.tla"), text)],
            shown: format!("{of}{name}.tla over {}", predicates.join(", ")),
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
fn vacuous_by<'s, E>(
    verdict: Verdict,
    strengthened: &'s [Strengthened],
    mut holds: impl FnMut(usize, &'s Strengthened) -> Result<bool, E>,
) -> Result<Verdict, E> {
    if !verdict.holds() {
        return Ok(verdict);
    }
    for (part, stronger) in strengthened.iter().enumerate() {
        if holds(part, stronger)? {
            return Ok(Verdict::Vacuous {
                part: stronger.part.clone(),
                by: stronger.by,
            });
        }
    }
    Ok(verdict)
}

/// Where each check a judgement of one machine asks of its state graph is in
/// the plan it is made by ([`together::settle`]).
#[derive(Debug)]
struct Questions<'a> {
    plan: Vec<Planned<'a>>,
    bounds: BoundChecks,
    /// That every macrostep ends.
    macrosteps: usize,
    /// Under `<sce:arrival when="settled"/>`, that the machine settles again.
    settles: Option<usize>,
    /// Each guarantee's checks, in document order, then each invariant's of
    /// the machine's own state (docs/adr/0115, D16).
    guarantees: Vec<GuaranteeChecks>,
}

/// Where one guarantee's checks are in a plan.
#[derive(Debug, Default)]
struct GuaranteeChecks {
    /// Its own check: an invariant's or a temporal property's. None for a
    /// `<sce:possible>`, decided over the graph of every possibility, and for
    /// a refinement, judged under a specification of its own.
    own: Option<usize>,
    /// Each of its parts made stronger, in order, asked only while it holds:
    /// an invariant's. A temporal guarantee's are run alone, once it holds.
    stronger: Vec<usize>,
    /// For a `<sce:possible>` that holds, the invariant that its condition
    /// never holds, which a run to its witness breaks.
    witness: Option<usize>,
}

/// The place of `planned` once it is added to `plan`.
fn push<'a>(plan: &mut Vec<Planned<'a>>, planned: Planned<'a>) -> usize {
    plan.push(planned);
    plan.len() - 1
}

/// Every check a judgement of `written` asks of its state graph, the witness
/// of each `<sce:possible>` among them where `witnessed` says its possibility
/// held: the bounds the search may reach, every macrostep ending, the machine
/// settling again where the environment waits, and each invariant and
/// temporal guarantee with each part of an invariant made stronger, the
/// guarantees and then the invariants of the machine's own state
/// (docs/adr/0115, D16), `witnessed` in that order.
fn questions<'a>(written: &'a PropertiesModule, witnessed: &[bool]) -> Questions<'a> {
    let mut plan = Vec::new();
    let bounds = BoundChecks::planned(written, &mut plan);
    let macrosteps = push(&mut plan, Planned::property(MACROSTEPS_END));
    let settles = written
        .arrives_settled
        .then(|| push(&mut plan, Planned::property(SETTLES_AGAIN)));
    let guarantees = written
        .guarantees
        .iter()
        .chain(&written.invariants)
        .enumerate()
        .map(|(at, guarantee)| {
            guarantee_checks(&mut plan, guarantee, witnessed.get(at) == Some(&true))
        })
        .collect();
    Questions {
        plan,
        bounds,
        macrosteps,
        settles,
        guarantees,
    }
}

/// The checks of `guarantee` added to `plan`: an invariant's own and each of
/// its parts made stronger, asked only while it holds; a temporal property's
/// own; and, where `witnessed` says a `<sce:possible>`'s possibility held,
/// the invariant its witness breaks. A `<sce:possible>`'s own and its parts'
/// are decided over the graph of every possibility, a refinement's under a
/// specification of its own, and a temporal guarantee's parts alone.
fn guarantee_checks<'a>(
    plan: &mut Vec<Planned<'a>>,
    guarantee: &'a Guarantee,
    witnessed: bool,
) -> GuaranteeChecks {
    let mut checks = GuaranteeChecks::default();
    match guarantee.judged {
        Judged::Invariant => {
            let own = push(plan, Planned::invariant(&guarantee.operator));
            checks.own = Some(own);
            for stronger in &guarantee.strengthened {
                let planned = Planned {
                    checked: Checked::Invariant(&stronger.operator),
                    while_held: Some(own),
                };
                checks.stronger.push(push(plan, planned));
            }
        }
        Judged::Temporal => {
            checks.own = Some(push(plan, Planned::property(&guarantee.operator)));
        }
        Judged::Possible | Judged::Refinement => {}
    }
    if let (Some(unseen), true) = (&guarantee.witness, witnessed) {
        checks.witness = Some(push(plan, Planned::invariant(unseen)));
    }
    checks
}

/// Where the checks of the bounds a search may reach are in a plan.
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
}

impl BoundChecks {
    /// The checks of the bounds a search of `written` may reach, added to
    /// `plan`.
    fn planned<'a>(written: &'a PropertiesModule, plan: &mut Vec<Planned<'a>>) -> Self {
        let integer_range = written
            .cuts()
            .then(|| push(plan, Planned::invariant(WITHIN_INTEGER_RANGE)));
        let hand_offs = (!written.children.is_empty())
            .then(|| push(plan, Planned::invariant(WITHIN_HAND_OFFS)));
        if written.arrives_settled {
            let capacities = written
                .capacities
                .iter()
                .map(|capacity| push(plan, Planned::invariant(capacity.queue.invariant())))
                .collect();
            return Self {
                integer_range,
                within_most: None,
                capacities,
                sent_counts: None,
                hand_offs,
            };
        }
        let within_most = (written.most != 0).then(|| push(plan, Planned::invariant(WITHIN_MOST)));
        let sent_counts = written
            .reads_order_of_sends()
            .then(|| push(plan, Planned::invariant(SENT_COUNTS_UNHELD)));
        Self {
            integer_range,
            within_most,
            capacities: Vec::new(),
            sent_counts,
            hand_offs,
        }
    }
}

/// What the bounds of a search say.
#[derive(Debug, Clone)]
struct Bounds {
    /// What a run that holds is said to show.
    holding: Verdict,
    /// Under `<sce:arrival when="settled"/>`, whether no step passes a
    /// capacity the document declares; none where the environment does not
    /// wait or the document declares none.
    kept: Option<Verdict>,
    /// The head of TLC's account of a step that passes one: the run that
    /// found it and the invariant it broke.
    kept_head: Option<String>,
}

/// Judge every guarantee in `verdicts` that held over each alteration of
/// the machine of `documents`, whose properties are `written`: every check
/// of an altered machine's state graph made together, as of the machine.
fn judge_coverage(
    documents: &Documents,
    written: &PropertiesModule,
    verdicts: &[PropertyVerdict],
    tools: tlc::Tools<'_>,
    resources: tlc::Resources,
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
        };
        // The altered module states each guarantee by the operator the
        // machine's own does: they are written from the same properties.
        let mut plan = Vec::new();
        let bound_checks = BoundChecks::planned(&altered, &mut plan);
        let own: Vec<Option<usize>> = held
            .iter()
            .map(|guarantee| match guarantee.judged {
                Judged::Invariant => Some(push(&mut plan, Planned::invariant(&guarantee.operator))),
                Judged::Temporal => Some(push(&mut plan, Planned::property(&guarantee.operator))),
                Judged::Possible | Judged::Refinement => None,
            })
            .collect();
        let found = runner.settle(&plan)?;
        let holding = runner.bounds_of(&bound_checks, &found).holding;
        let decided = runner.possibles(&held, false)?;
        let mut noticed_by = Vec::new();
        let mut not_judged = None;
        for (place, guarantee) in held.iter().enumerate() {
            let verdict = if let Some(own) = own[place] {
                verdict_of(&found[own], plan[own].checked, &holding)
            } else if let Some(decided) = &decided[place] {
                possible_verdict(decided.possible.clone(), &holding)
            } else {
                runner
                    .alone(guarantee.judged, &guarantee.operator, &holding, false)?
                    .0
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

/// Write the machine's model, the flat module it extends and the module of
/// assumptions that one extends, the properties module and the modules of
/// the promise the properties declare the machine refines (docs/adr/0156,
/// D6) into `dir`, where every run reads them beside the semantics each run
/// is staged with (`super::stage_modules`).
pub(super) fn stage_modules(dir: &Path, written: &PropertiesModule) -> Result<(), FormalError> {
    let flat = written.machine.flat_module();
    let assumptions = written.machine.assumptions_module();
    let promise = written
        .refinement
        .iter()
        .flat_map(|refinement| &refinement.modules)
        .map(|(module, text)| (module.as_str(), text.as_str()));
    for (module, text) in [
        (
            written.machine.module.as_str(),
            written.machine.text.as_str(),
        ),
        (flat.as_str(), written.machine.flat.as_str()),
        (assumptions.as_str(), written.machine.assumptions.as_str()),
        (written.module.as_str(), written.text.as_str()),
    ]
    .into_iter()
    .chain(promise)
    {
        stage_module(dir, module, text)?;
    }
    // docs/adr/0214, the amendment of 2026-12-09, S20: each child the
    // machine's model composes is a copy of its flat module, which extends
    // its module of assumptions.
    for child in &written.children {
        stage_module(dir, &child.model.flat_module(), &child.model.flat)?;
        stage_module(
            dir,
            &child.model.assumptions_module(),
            &child.model.assumptions,
        )?;
    }
    Ok(())
}

/// Write the module `module`, whose text is `text`, into `dir`, where a run
/// reads it.
fn stage_module(dir: &Path, module: &str, text: &str) -> Result<(), FormalError> {
    let path = dir.join(format!("{module}.tla"));
    std::fs::write(&path, text).map_err(|e| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!("cannot write {}: {e}", path.display()),
    })
}

/// The runs of one judgement, over the modules staged once.
pub(super) struct Runner<'a> {
    pub(super) tools: tlc::Tools<'a>,
    pub(super) sources: &'a Path,
    pub(super) written: &'a PropertiesModule,
    pub(super) resources: tlc::Resources,
}

/// What `AG EF` decided over the one graph of every `<sce:possible>` of a
/// judgement: of the guarantee, and of each of its parts made stronger where
/// they were asked, in order.
#[derive(Debug, Clone)]
struct Decided {
    possible: Result<bool, String>,
    stronger: Vec<Result<bool, String>>,
}

/// The predicates the one graph of every `<sce:possible>` among
/// `guarantees` decides `AG EF` of, in order: each such guarantee's own and,
/// where `stronger`, each of its parts made stronger after it.
fn possible_predicates<'g>(guarantees: &[&'g Guarantee], stronger: bool) -> Vec<&'g str> {
    let mut predicates: Vec<&str> = Vec::new();
    for guarantee in guarantees {
        if guarantee.judged != Judged::Possible {
            continue;
        }
        predicates.push(&guarantee.operator);
        if stronger {
            predicates.extend(
                guarantee
                    .strengthened
                    .iter()
                    .map(|part| part.operator.as_str()),
            );
        }
    }
    predicates
}

/// What each `<sce:possible>` among `guarantees` is decided to be, by the one
/// graph `decide` writes of a module that carries every predicate it is
/// given, in order (docs/adr/0115, D9; [`possible_predicates`]): each such
/// guarantee's own and, where `stronger`, each of its parts made stronger.
/// None for a guarantee of another form, and no run where none is a
/// `<sce:possible>`.
fn decide_possibles(
    guarantees: &[&Guarantee],
    stronger: bool,
    decide: impl FnOnce(&[&str]) -> Result<Result<Vec<bool>, String>, FormalError>,
) -> Result<Vec<Option<Decided>>, FormalError> {
    let predicates = possible_predicates(guarantees, stronger);
    if predicates.is_empty() {
        return Ok(vec![None; guarantees.len()]);
    }
    let count = predicates.len();
    let mut each = match decide(&predicates)? {
        Ok(held) => held.into_iter().map(Ok).collect::<Vec<_>>(),
        Err(why) => vec![Err(why); count],
    }
    .into_iter();
    let mut decided = Vec::with_capacity(guarantees.len());
    for guarantee in guarantees {
        if guarantee.judged != Judged::Possible {
            decided.push(None);
            continue;
        }
        let possible = each.next().expect("an answer for each predicate");
        let parts = if stronger {
            guarantee
                .strengthened
                .iter()
                .map(|_| each.next().expect("an answer for each predicate"))
                .collect()
        } else {
            Vec::new()
        };
        decided.push(Some(Decided {
            possible,
            stronger: parts,
        }));
    }
    Ok(decided)
}

/// Why a check was not answered: the run that made it alone answered
/// neither of TLC's verdicts, its status and what it printed read as
/// [`not_answered`] reads them, `what` what it was to decide; or it was not
/// asked.
fn unanswered(found: &Outcome, what: &str) -> String {
    match found {
        Outcome::Unanswered(answer) | Outcome::Broken(answer) => {
            not_answered(what, answer.status, &answer.output)
        }
        Outcome::Holds | Outcome::Unasked => UNASKED.to_string(),
    }
}

/// Why a check that was never asked is not judged.
const UNASKED: &str =
    "no run asked it: it is asked only while the guarantee it makes stronger holds";

/// What `found` says of `checked`, as [`classify`] reads a run of it alone;
/// `holding` is what a run that holds is said to show.
fn verdict_of(found: &Outcome, checked: Checked<'_>, holding: &Verdict) -> Verdict {
    match found {
        Outcome::Holds => holding.clone(),
        Outcome::Broken(answer) | Outcome::Unanswered(answer) => {
            classify(answer, checked.broken_by(), holding)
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

impl Runner<'_> {
    /// Every check of `plan` made by as few runs of the properties module as
    /// TLC's answers allow ([`together::settle`]): under the live
    /// specification where any is a temporal property, whose states are the
    /// safe one's, so an invariant broken under it is broken by the same
    /// state; under the safe one otherwise.
    fn settle(&self, plan: &[Planned<'_>]) -> Result<Vec<Outcome>, FormalError> {
        let spec = if plan
            .iter()
            .any(|planned| matches!(planned.checked, Checked::Property(_)))
        {
            Spec::Live
        } else {
            Spec::Safe
        };
        together::settle(plan, |checks| {
            let (invariants, properties) = together::listed(checks);
            let _step = super::progress::step(together::step_of(checks));
            self.run(
                spec,
                Check::Together {
                    invariants: &invariants,
                    properties: &properties,
                },
            )
        })
    }

    /// What `found` says of `checked`, with the scenario of a violation
    /// ([`verdict_of`], [`with_scenario`]).
    fn said(&self, found: &Outcome, checked: Checked<'_>, holding: &Verdict) -> Verdict {
        let verdict = verdict_of(found, checked, holding);
        match found {
            Outcome::Broken(answer) => self.read_scenario(verdict, &answer.output),
            Outcome::Holds | Outcome::Unanswered(_) | Outcome::Unasked => verdict,
        }
    }

    /// What a run that holds is said to show, and, where the environment
    /// waits for the machine to settle, whether no step passes a capacity the
    /// document declares (docs/adr/0115, D15), each made by a run of its
    /// bounds' checks.
    pub(super) fn bounds(&self) -> Result<(Verdict, Option<Verdict>), FormalError> {
        let mut plan = Vec::new();
        let checks = BoundChecks::planned(self.written, &mut plan);
        let found = self.settle(&plan)?;
        let bounds = self.bounds_of(&checks, &found);
        Ok((bounds.holding, bounds.kept))
    }

    /// What the bounds' `checks` say, `found` what the runs answered of
    /// every check of their plan. There no count of arrivals bounds the
    /// search where the environment waits for the machine to settle, and each
    /// queue's capacity does: one the document declares is a violation where
    /// a step would pass it, since the runtime refuses that step, and is a
    /// bound the search reached besides, since the model does not take the
    /// step; one it does not declare is a bound reached alone. Either way
    /// TLC's integer range is a bound of its own where a step can be withheld
    /// at it, and so is a hand-off to a child withheld, and the sets of values
    /// the exploration names are bounds every run is within.
    fn bounds_of(&self, checks: &BoundChecks, found: &[Outcome]) -> Bounds {
        let range = match checks.integer_range.map(|at| &found[at]) {
            None | Some(Outcome::Holds) => Ok(false),
            Some(Outcome::Broken(_)) => Ok(true),
            Some(other) => Err(unanswered(
                other,
                "whether a step was withheld at TLC's integers",
            )),
        };
        let handed = match checks.hand_offs.map(|at| &found[at]) {
            None | Some(Outcome::Holds) => Ok(false),
            Some(Outcome::Broken(_)) => Ok(true),
            Some(other) => Err(unanswered(
                other,
                "whether a hand-off to a child was withheld",
            )),
        };
        let named = &self.written.machine.tables.bounds;
        if !self.written.arrives_settled {
            let holding = match checks.within_most.map(|at| &found[at]) {
                None | Some(Outcome::Holds) => Verdict::HoldsOfTheWholeSpace,
                Some(Outcome::Broken(_)) => Verdict::HoldsWithin {
                    bounds: vec![format!(
                        "the most events from outside ({})",
                        self.written.most
                    )],
                },
                Some(other) => Verdict::NotJudged {
                    why: unanswered(other, "whether the most events were reached"),
                },
            };
            // docs/adr/0214, D16: a guarantee of the order of sends is read
            // where no count it compares is held, and a search that reached
            // the hold judged nothing past it.
            let holding = match checks.sent_counts.map(|at| &found[at]) {
                None | Some(Outcome::Holds) => holding,
                Some(Outcome::Broken(_)) => within_named(holding, &[order_hold(self.written.most)]),
                Some(other) => Verdict::NotJudged {
                    why: unanswered(
                        other,
                        "whether a count an order of sends compares reached the hold",
                    ),
                },
            };
            let holding = within_integer_range(within_named(holding, named), range);
            return Bounds {
                holding: within_bound(holding, handed, HAND_OFF_BOUND),
                kept: None,
                kept_head: None,
            };
        }
        let mut reached = Vec::new();
        let mut unanswered_at = None;
        let mut passed = None;
        for (capacity, &at) in self.written.capacities.iter().zip(&checks.capacities) {
            match &found[at] {
                Outcome::Holds => {}
                Outcome::Broken(answer) => {
                    reached.push(capacity.bound());
                    if capacity.declared && passed.is_none() {
                        let verdict = self.read_scenario(
                            Verdict::Violated {
                                run: account(&answer.output),
                                scenario: None,
                            },
                            &answer.output,
                        );
                        let head =
                            super::progress::violation_head(answer.run, capacity.queue.invariant());
                        passed = Some((verdict, head));
                    }
                }
                other => {
                    if unanswered_at.is_none() {
                        unanswered_at = Some(Verdict::NotJudged {
                            why: unanswered(
                                other,
                                &format!("whether a step passes {}", capacity.bound()),
                            ),
                        });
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
        let holding = within_bound(holding, handed, HAND_OFF_BOUND);
        let declared = self
            .written
            .capacities
            .iter()
            .any(|capacity| capacity.declared);
        // A step passes a capacity only where the document declares it.
        let (kept, kept_head) = match passed {
            Some((verdict, head)) => (Some(verdict), Some(head)),
            None => (declared.then(|| holding.clone()), None),
        };
        Bounds {
            holding,
            kept,
            kept_head,
        }
    }

    /// What `AG EF` decides of each `<sce:possible>` among `guarantees`, and
    /// of each of its parts made stronger where `stronger` asks, over the
    /// one graph of a module that carries them all ([`decide_possibles`]).
    fn possibles(
        &self,
        guarantees: &[&Guarantee],
        stronger: bool,
    ) -> Result<Vec<Option<Decided>>, FormalError> {
        decide_possibles(guarantees, stronger, |predicates| self.decide(predicates))
    }

    /// `AG EF` of each of `predicates`, decided over the one graph of the
    /// module that carries them all, in order; or why the graph was not read.
    /// The judgement asks it before any other run, so it is never made where
    /// the machine's model writes a literal TLC cannot hold, refused as a run
    /// of the properties module is ([`beyond_tlc`]).
    fn decide(&self, predicates: &[&str]) -> Result<Result<Vec<bool>, String>, FormalError> {
        if let Some(refused) = beyond_tlc(&self.written.module, &self.written.machine) {
            return Err(refused);
        }
        let (name, text) = self.written.possibles_module(predicates);
        let _step = super::progress::step(together::step_of_names(predicates));
        super::models::possible_over_each(
            self.tools,
            self.sources,
            (name.as_str(), text.as_str()),
            &self.written.config(Spec::Possible, Check::Nothing),
            self.resources,
            predicates.len(),
        )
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
        let answer = tlc::run(&tlc::Run {
            tools: self.tools,
            sources: self.sources,
            module,
            config_name: &config_name,
            config_text: &self.written.config(spec, check),
            extra: &[],
            resources: self.resources,
            write_graph: false,
        })?;
        match overflowed(module, &answer) {
            Some(refused) => Err(refused),
            None => Ok(answer),
        }
    }

    /// What a run of its own says of `operator`, judged as `judged`, with
    /// the scenario of a violation where `scenario` is asked, and the number
    /// of the run that found the violation it says, where it says one: a
    /// refinement, judged under a specification of its own, and a part of a
    /// temporal guarantee made stronger, which TLC would not name broken
    /// among others.
    fn alone(
        &self,
        judged: Judged,
        operator: &str,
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
            Judged::Possible => {
                let decided = self.decide(&[operator])?.map(|each| each[0]);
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
/// judged, since no lane could replay it. `rows` and `tables` are the
/// machine's, as [`scenario_of`] reads them.
fn with_scenario(
    verdict: Verdict,
    output: &str,
    rows: &[Option<Fired>],
    tables: &ModelTables,
) -> Verdict {
    match verdict {
        Verdict::Violated {
            run,
            scenario: None,
        } => match scenario_of(output, rows, tables) {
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
/// `tables` holds them in (docs/adr/0156, D17).
pub(super) fn scenario_of(
    output: &str,
    rows: &[Option<Fired>],
    tables: &ModelTables,
) -> Result<RunTrace, String> {
    behaviour::read(output).and_then(|read| behaviour::scenario(&read, rows, tables))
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

/// TLC's account of a violation: its report from the first error on, the
/// behaviour that shows it, cut to its last 8000 characters.
fn account(output: &str) -> String {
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
    tlc::violated_invariants(&answer.output)
        .iter()
        .any(|name| name == NO_OVERFLOW || name == COPIES_NO_OVERFLOW)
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

/// Why a run judged nothing: what it was to decide, TLC's status, and SANY's
/// report of the module it refused ([`tlc::sany_report`]), or else the end
/// of what TLC printed.
pub(super) fn not_answered(what: &str, status: i32, output: &str) -> String {
    let shown = tlc::sany_report(output).unwrap_or_else(|| {
        let lines: Vec<&str> = output.lines().collect();
        lines[lines.len().saturating_sub(12)..].join("\n")
    });
    format!("TLC answered {status} where it was to decide {what}:\n{shown}")
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let passed = answer(
            "Error: Invariant NoOverflow is violated.\nError: The behavior up to this point is:\n",
        );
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
        let copies = answer("Error: Invariant CopiesNoOverflow is violated.\n");
        assert!(
            overflowed("turnstileProperties", &copies).is_some(),
            "a copy's queue passed"
        );
        for output in [
            "Error: Invariant Guarantee1 is violated.\n",
            "Model checking completed. No error has been found.\n",
        ] {
            assert!(
                overflowed("turnstileProperties", &answer(output)).is_none(),
                "{output}"
            );
        }
    }

    /// One change of a valid record the schema must refuse, by what it breaks.
    type Mutation = (&'static str, fn(&mut serde_json::Value));

    fn schema() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../schemas/sce-formal-verdicts.v1.schema.json"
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
            generator: crate::GENERATOR_SOURCE_DIGEST.to_string(),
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
        judgement(vec![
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
        ])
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
        assert!(
            validator.validate(&valid).is_ok(),
            "the control record must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 6] = [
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
                "Error: Invariant G is violated.\n",
                &[],
                &ModelTables::default()
            ),
            Verdict::NotJudged { why }
                if why.starts_with("TLC found a run that breaks it, which is not read as a scenario")
        ));
        let output = "Error: Invariant G is violated.\n\
                      Error: The behavior up to this point is:\n\
                      State 1: <Initial predicate>\n\
                      /\\ active = [s_a |-> FALSE]\n\
                      /\\ told = [exited |-> <<>>, fired |-> <<>>, entered |-> <<>>]\n\
                      \n\
                      State 2: <PStart line 1, col 1 to line 1, col 9 of module M>\n\
                      /\\ active = [s_a |-> TRUE]\n\
                      /\\ told = [exited |-> <<>>, fired |-> <<1>>, entered |-> <<\"a\">>, called |-> <<>>]\n\
                      \n";
        match with_scenario(violated, output, &[], &ModelTables::default()) {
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
                &ModelTables::default()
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
        let fixture = |name: &str| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/formal_properties")
                .join(name)
        };
        let documents = crate::formal::properties::read(
            &fixture("turnstile_properties.scxml"),
            &fixture("turnstile_exploration.scxml"),
            crate::formal::document_model::Reading::default(),
        )
        .expect("the turnstile's documents");
        crate::formal::properties::write(&documents).expect("a module")
    }

    /// A run of TLC that breaks the first invariant among `checks` that
    /// `broken` names, as TLC names it; else, where `broken` names one of its
    /// temporal properties, one that breaks a property it does not name;
    /// else one that holds.
    fn tlc_breaking(broken: &[&str], run: usize, checks: &[Checked<'_>]) -> tlc::Answer {
        let named = |checked: &Checked<'_>| broken.contains(&checked.name());
        let (status, output) = match checks
            .iter()
            .find(|checked| matches!(checked, Checked::Invariant(_)) && named(checked))
        {
            Some(invariant) => (
                tlc::SAFETY,
                format!("Error: Invariant {} is violated.\n", invariant.name()),
            ),
            None if checks.iter().any(named) => (
                tlc::LIVENESS,
                "Error: Temporal properties were violated.\n".to_string(),
            ),
            None => (
                tlc::HOLDS,
                "Model checking completed. No error has been found.\n".to_string(),
            ),
        };
        tlc::Answer {
            run,
            status,
            output,
            graph: None,
        }
    }

    /// docs/adr/0115, D15, "One search for many checks": a document of
    /// several guarantees, none of whose checks is broken, is judged by one
    /// run of the properties module. Turns red if the plan of a judgement
    /// leaves out the bound, the macrosteps or a guarantee's own check or
    /// one of its parts made stronger, or if a plan no check of which is
    /// broken is made by more than one run.
    #[test]
    fn a_document_none_of_whose_checks_is_broken_is_one_run() {
        let written = turnstile();
        let questions = questions(&written, &[]);
        let mut planned: Vec<&str> = questions
            .plan
            .iter()
            .map(|planned| planned.checked.name())
            .collect();
        planned.sort_unstable();
        let mut expected = vec![WITHIN_MOST, MACROSTEPS_END];
        for guarantee in &written.guarantees {
            match guarantee.judged {
                Judged::Invariant => {
                    expected.push(&guarantee.operator);
                    expected.extend(
                        guarantee
                            .strengthened
                            .iter()
                            .map(|part| part.operator.as_str()),
                    );
                }
                Judged::Temporal => expected.push(&guarantee.operator),
                Judged::Possible | Judged::Refinement => {}
            }
        }
        if written.cuts() {
            expected.push(WITHIN_INTEGER_RANGE);
        }
        expected.sort_unstable();
        assert_eq!(planned, expected);
        assert!(
            written
                .guarantees
                .iter()
                .any(|guarantee| guarantee.judged == Judged::Invariant)
                && written
                    .guarantees
                    .iter()
                    .any(|guarantee| guarantee.judged == Judged::Temporal),
            "the turnstile asks invariants and temporal properties both"
        );
        let mut runs = 0;
        let found = together::settle(&questions.plan, |checks| {
            runs += 1;
            Ok::<_, std::convert::Infallible>(tlc_breaking(&[], runs, checks))
        })
        .expect("every run answers");
        assert_eq!(runs, 1);
        assert!(found.iter().all(Outcome::holds), "{found:?}");
    }

    /// docs/adr/0115, D15, "Vacuity": a guarantee checked with the others is
    /// said what a judge that ran each check alone said of it, in each of
    /// the ways its checks can be broken. Turns red if a part made stronger
    /// is read as holding where its run broke it, or as broken where it held,
    /// if a part is asked of a guarantee that is broken, or if the parts are
    /// not asked in their order.
    #[test]
    fn a_guarantee_checked_with_the_others_is_said_what_it_was_alone() {
        let written = turnstile();
        let holding = Verdict::HoldsOfTheWholeSpace;
        let mut every_part = Vec::new();
        let mut first_parts = Vec::new();
        let mut owns = Vec::new();
        for guarantee in &written.guarantees {
            if guarantee.judged == Judged::Invariant {
                every_part.extend(
                    guarantee
                        .strengthened
                        .iter()
                        .map(|part| part.operator.as_str()),
                );
                first_parts.extend(
                    guarantee
                        .strengthened
                        .first()
                        .map(|part| part.operator.as_str()),
                );
            }
            if matches!(guarantee.judged, Judged::Invariant | Judged::Temporal) {
                owns.push(guarantee.operator.as_str());
            }
        }
        assert!(
            !every_part.is_empty(),
            "the turnstile's invariants have parts"
        );
        let ways: Vec<Vec<&str>> = vec![
            Vec::new(),
            every_part.clone(),
            first_parts,
            owns.iter().chain(&every_part).copied().collect(),
            owns.iter().skip(1).chain(&every_part).copied().collect(),
        ];
        for broken in &ways {
            let alone: Vec<String> = written
                .guarantees
                .iter()
                .filter(|guarantee| {
                    matches!(guarantee.judged, Judged::Invariant | Judged::Temporal)
                })
                .map(|guarantee| {
                    let held = |operator: &str| !broken.contains(&operator);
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

            let questions = questions(&written, &[]);
            let mut runs = 0;
            let found = together::settle(&questions.plan, |checks| {
                runs += 1;
                Ok::<_, std::convert::Infallible>(tlc_breaking(broken, runs, checks))
            })
            .expect("every run answers");
            let mut together_said = Vec::new();
            for (at, guarantee) in written.guarantees.iter().enumerate() {
                let checks = &questions.guarantees[at];
                let Some(own) = checks.own else {
                    continue;
                };
                let verdict = verdict_of(&found[own], questions.plan[own].checked, &holding);
                let verdict = match guarantee.judged {
                    Judged::Invariant => vacuous_by(verdict, &guarantee.strengthened, |part, _| {
                        Ok::<_, std::convert::Infallible>(found[checks.stronger[part]].holds())
                    })
                    .expect("no part fails"),
                    Judged::Temporal | Judged::Possible | Judged::Refinement => verdict,
                };
                together_said.push(verdict.to_string());
            }
            assert_eq!(together_said, alone, "broken: {broken:?}");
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
        };
        let parts = [part("a"), part("b"), part("c")];
        let mut asked = Vec::new();
        let verdict = vacuous_by(Verdict::HoldsOfTheWholeSpace, &parts, |at, stronger| {
            asked.push(stronger.operator.clone());
            Ok::<_, std::convert::Infallible>(at == 1)
        })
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
        let verdict = vacuous_by(violated, &parts, |_, _| -> Result<bool, ()> {
            panic!("a part was asked of a guarantee that does not hold")
        })
        .expect("no part is asked");
        assert!(matches!(verdict, Verdict::Violated { .. }));
    }

    /// docs/adr/0115, D9: every `<sce:possible>` and each of its parts made
    /// stronger is decided over one graph. Turns red if the predicates are
    /// not given to the one run in the guarantees' order, a part after its
    /// guarantee, if a guarantee of another form is given a decision, or if
    /// the graph's answers are given to other predicates than they were
    /// decided of.
    #[test]
    fn every_possibility_is_decided_over_one_graph() {
        let guarantee = |req: &str, judged: Judged, parts: &[&str]| Guarantee {
            req: req.to_string(),
            form: "possible",
            judged,
            operator: format!("{req}Holds"),
            strengthened: parts
                .iter()
                .map(|part| Strengthened {
                    part: part.to_string(),
                    by: false,
                    operator: format!("{req}{part}"),
                })
                .collect(),
            witness: None,
        };
        let first = guarantee("P1", Judged::Possible, &["A", "B"]);
        let invariant = guarantee("I1", Judged::Invariant, &["C"]);
        let second = guarantee("P2", Judged::Possible, &[]);
        let guarantees = [&first, &invariant, &second];
        let mut given = Vec::new();
        let decided = decide_possibles(&guarantees, true, |predicates| {
            given.push(predicates.join(" "));
            Ok(Ok(vec![true, false, true, false]))
        })
        .expect("decided");
        assert_eq!(given, ["P1Holds P1A P1B P2Holds"]);
        assert!(decided[1].is_none());
        let first = decided[0].as_ref().expect("the first possibility");
        assert_eq!(first.possible, Ok(true));
        assert_eq!(first.stronger, [Ok(false), Ok(true)]);
        let second = decided[2].as_ref().expect("the second possibility");
        assert_eq!(second.possible, Ok(false));
        assert!(second.stronger.is_empty());

        let unread = decide_possibles(&guarantees, false, |predicates| {
            assert_eq!(predicates, ["P1Holds", "P2Holds"]);
            Ok(Err("no graph".to_string()))
        })
        .expect("decided");
        assert_eq!(
            unread[2].as_ref().map(|decided| decided.possible.clone()),
            Some(Err("no graph".to_string()))
        );

        let none = decide_possibles(&[&invariant], true, |_| -> Result<_, FormalError> {
            panic!("a run was made where no guarantee is a possibility")
        })
        .expect("nothing to decide");
        assert!(none.iter().all(Option::is_none));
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

    /// Turns red if a judgement of the modules alone leaves out a root a run
    /// of the judge names: the properties module, or the module that carries
    /// the condition of every `<sce:possible>` and of each of its parts made
    /// stronger, staged for its run alone beside the modules every run reads,
    /// as `super::models::possible_over_each` stages it.
    #[test]
    fn the_modules_read_alone_are_the_roots_the_runs_name() {
        let written = turnstile();
        let possible: Vec<&Guarantee> = written
            .guarantees
            .iter()
            .filter(|guarantee| guarantee.judged == Judged::Possible)
            .collect();
        assert_eq!(possible.len(), 1, "TURN-5 alone is a <sce:possible>");
        assert!(
            !possible[0].strengthened.is_empty(),
            "TURN-5 has a part made stronger"
        );
        let operators: Vec<&str> = std::iter::once(possible[0].operator.as_str())
            .chain(
                possible[0]
                    .strengthened
                    .iter()
                    .map(|stronger| stronger.operator.as_str()),
            )
            .collect();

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
            format!("`m`: {carried}.tla over {}", operators.join(", "))
        );
        assert_eq!(
            read[1].beside,
            [(
                format!("{carried}.tla"),
                written.possibles_module(&operators).1
            )]
        );
        assert!(
            read[1].beside[0]
                .1
                .contains(&format!("EXTENDS {}\n", written.module)),
            "{}",
            read[1].beside[0].1
        );
    }
}
