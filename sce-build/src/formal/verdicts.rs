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
    Check, Documents, Guarantee, Judged, PropertiesModule, Spec, COPIES_NO_OVERFLOW,
    HAND_OFF_BOUND, INTEGER_RANGE, MACROSTEPS_END, SENT_COUNTS_UNHELD, SETTLES_AGAIN,
    WITHIN_HAND_OFFS, WITHIN_INTEGER_RANGE, WITHIN_MOST,
};
use super::{behaviour, coverage, tlc, toolchain, FormalError, WorkDir};
use crate::run_trace::{Fired, RunTrace};

pub mod composition;
pub mod deployment;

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

    let (holding, capacities) = runner.bounds()?;

    let ended = runner.run(Spec::Live, Check::Property(MACROSTEPS_END))?;
    let macrosteps = runner.read_scenario(classify(&ended, tlc::LIVENESS, &holding), &ended.output);
    (report_to.out)(&format!("{MACROSTEPS_LINE}: {macrosteps}"));
    // docs/adr/0115, D15: under the environment that waits, the machine
    // settles again, judged with the interpreter's weak fairness.
    let settles = if written.arrives_settled {
        let again = runner.run(Spec::Live, Check::Property(SETTLES_AGAIN))?;
        Some(runner.read_scenario(classify(&again, tlc::LIVENESS, &holding), &again.output))
    } else {
        None
    };
    for (line, verdict) in [(SETTLES_LINE, &settles), (CAPACITIES_LINE, &capacities)] {
        if let Some(verdict) = verdict {
            (report_to.out)(&format!("{line}: {verdict}"));
            if let Verdict::Violated { run, .. } = verdict {
                (report_to.detail)(run);
            }
        }
    }
    if !written.assumptions.is_empty() {
        (report_to.out)(&format!(
            "assumed and not discharged: {}",
            written.assumptions.join(", ")
        ));
    }

    let mut verdicts = Vec::with_capacity(written.guarantees.len());
    for (at, guarantee) in written.guarantees.iter().enumerate() {
        let _step = super::progress::step(format!(
            "guarantee {} of {}, {}",
            at + 1,
            written.guarantees.len(),
            guarantee.req
        ));
        verdicts.push(runner.property(guarantee, &holding, report_to)?);
    }
    // docs/adr/0115, D16: each invariant of the machine's own state, judged
    // as a guarantee in the same form is, and recorded apart.
    let mut invariants = Vec::with_capacity(written.invariants.len());
    for (at, invariant) in written.invariants.iter().enumerate() {
        let _step = super::progress::step(format!(
            "invariant {} of {}, {}",
            at + 1,
            written.invariants.len(),
            invariant.req
        ));
        invariants.push(runner.property(invariant, &holding, report_to)?);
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
        settles,
        capacities,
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
/// module that carries the condition of each `<sce:possible>` and of each
/// of its parts made stronger ([`PropertiesModule::possible_module`]),
/// staged for its run alone. `of` begins each one's line.
pub(super) fn roots<'a>(
    sources: &'a Path,
    written: &PropertiesModule,
    of: &str,
) -> Vec<ParseRoot<'a>> {
    roots_over(
        sources,
        &written.module,
        &written.guarantees,
        |operator| written.possible_module(operator),
        of,
    )
}

/// The root of each run over `module`, staged in `sources`, that judges
/// `guarantees`: `module` itself, and the module `possible` writes of each
/// operator a `<sce:possible>` is judged by, its own and each of its parts
/// made stronger, staged for its run alone, as [`super::models::possible_over`]
/// stages it. `of` begins each one's line.
pub(super) fn roots_over<'a>(
    sources: &'a Path,
    module: &str,
    guarantees: &[Guarantee],
    possible: impl Fn(&str) -> (String, String),
    of: &str,
) -> Vec<ParseRoot<'a>> {
    let mut roots = vec![ParseRoot {
        sources,
        module: module.to_string(),
        beside: Vec::new(),
        shown: format!("{of}{module}.tla"),
    }];
    for guarantee in guarantees
        .iter()
        .filter(|guarantee| guarantee.judged == Judged::Possible)
    {
        let operators = std::iter::once(guarantee.operator.as_str()).chain(
            guarantee
                .strengthened
                .iter()
                .map(|stronger| stronger.operator.as_str()),
        );
        for operator in operators {
            let (name, text) = possible(operator);
            roots.push(ParseRoot {
                sources,
                beside: vec![(format!("{name}.tla"), text)],
                shown: format!("{of}{name}.tla over {operator}"),
                module: name,
            });
        }
    }
    roots
}

/// Judge every guarantee in `verdicts` that held over each alteration of
/// the machine of `documents`, whose properties are `written`.
fn judge_coverage(
    documents: &Documents,
    written: &PropertiesModule,
    verdicts: &[PropertyVerdict],
    tools: tlc::Tools<'_>,
    resources: tlc::Resources,
) -> Result<Coverage, FormalError> {
    let held: Vec<&super::properties::Guarantee> = written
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
        let (holding, _) = runner.bounds()?;
        let mut noticed_by = Vec::new();
        let mut not_judged = None;
        for guarantee in &held {
            match runner.judged(guarantee.judged, &guarantee.operator, &holding)? {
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

impl Runner<'_> {
    /// The verdict of `property`, a guarantee or an invariant (docs/adr/0115,
    /// D15 and D16): vacuous where it still holds with a part made stronger,
    /// and with its witness where it is a possibility that holds; reported
    /// to `report_to` as it is judged.
    fn property(
        &self,
        property: &super::properties::Guarantee,
        holding: &Verdict,
        report_to: &mut Report<'_>,
    ) -> Result<PropertyVerdict, FormalError> {
        let mut verdict = self.verdict(property.judged, &property.operator, holding)?;
        if verdict.holds() {
            for stronger in &property.strengthened {
                if self
                    .judged(property.judged, &stronger.operator, holding)?
                    .holds()
                {
                    verdict = Verdict::Vacuous {
                        part: stronger.part.clone(),
                        by: stronger.by,
                    };
                    break;
                }
            }
        }
        let mut witness = None;
        if let (true, Some(unseen)) = (verdict.holds(), &property.witness) {
            match self.witness(unseen)? {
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
        if let Verdict::Violated { run, .. } = &judged.verdict {
            (report_to.detail)(run);
        }
        Ok(judged)
    }

    /// What a run that holds is said to show, and, where the environment
    /// waits for the machine to settle, whether no step passes a capacity the
    /// document declares (docs/adr/0115, D15). There no count of arrivals
    /// bounds the search, and each queue's capacity does: one the document
    /// declares is a violation where a step would pass it, since the runtime
    /// refuses that step, and is a bound the search reached besides, since
    /// the model does not take the step; one it does not declare is a bound
    /// reached alone. Either way TLC's integer range is a bound of its own
    /// where a step can be withheld at it ([`Runner::integer_range`]), and so
    /// is a hand-off to a child withheld ([`Runner::hand_offs`]).
    pub(super) fn bounds(&self) -> Result<(Verdict, Option<Verdict>), FormalError> {
        let range = self.integer_range()?;
        let handed = self.hand_offs()?;
        let named = &self.written.machine.tables.bounds;
        if !self.written.arrives_settled {
            let holding = within_named(self.holding()?, named);
            let holding = within_integer_range(holding, range);
            return Ok((within_bound(holding, handed, HAND_OFF_BOUND), None));
        }
        let mut reached = Vec::new();
        let mut unanswered = None;
        let mut passed = None;
        for capacity in &self.written.capacities {
            let answer = self.run(Spec::Safe, Check::Invariant(capacity.queue.invariant()))?;
            match answer.status {
                tlc::HOLDS => {}
                tlc::SAFETY => {
                    reached.push(capacity.bound());
                    if capacity.declared && passed.is_none() {
                        passed = Some(self.read_scenario(
                            Verdict::Violated {
                                run: account(&answer.output),
                                scenario: None,
                            },
                            &answer.output,
                        ));
                    }
                }
                status => {
                    if unanswered.is_none() {
                        unanswered = Some(Verdict::NotJudged {
                            why: not_answered(
                                &format!("whether a step passes {}", capacity.bound()),
                                status,
                                &answer.output,
                            ),
                        });
                    }
                }
            }
        }
        let holding = match unanswered {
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
        let kept = declared.then(|| passed.unwrap_or_else(|| holding.clone()));
        Ok((holding, kept))
    }

    /// What a run that holds is said to show where arrivals are counted: the
    /// whole space, or within the bounds the search reached, or nothing where
    /// that could not be read.
    fn holding(&self) -> Result<Verdict, FormalError> {
        let holding = if self.written.most == 0 {
            Verdict::HoldsOfTheWholeSpace
        } else {
            let answer = self.run(Spec::Safe, Check::Invariant(WITHIN_MOST))?;
            match answer.status {
                tlc::HOLDS => Verdict::HoldsOfTheWholeSpace,
                tlc::SAFETY => Verdict::HoldsWithin {
                    bounds: vec![format!(
                        "the most events from outside ({})",
                        self.written.most
                    )],
                },
                status => Verdict::NotJudged {
                    why: not_answered(
                        "whether the most events were reached",
                        status,
                        &answer.output,
                    ),
                },
            }
        };
        if !self.written.reads_order_of_sends() {
            return Ok(holding);
        }
        // docs/adr/0214, D16: a guarantee of the order of sends is read where
        // no count it compares is held, and a search that reached the hold
        // judged nothing past it.
        let answer = self.run(Spec::Safe, Check::Invariant(SENT_COUNTS_UNHELD))?;
        Ok(match answer.status {
            tlc::HOLDS => holding,
            tlc::SAFETY => within_named(holding, &[order_hold(self.written.most)]),
            status => Verdict::NotJudged {
                why: not_answered(
                    "whether a count an order of sends compares reached the hold",
                    status,
                    &answer.output,
                ),
            },
        })
    }

    /// Whether the search withheld a step of the machine because what it
    /// would compute leaves TLC's integers (docs/adr/0156, D17): `Ok(true)`
    /// where a run of [`WITHIN_INTEGER_RANGE`] found one, `Ok(false)` where it
    /// found none or no step of the machine can be withheld so
    /// ([`PropertiesModule::cuts`]), and why not where the run did not
    /// answer.
    fn integer_range(&self) -> Result<Result<bool, String>, FormalError> {
        if !self.written.cuts() {
            return Ok(Ok(false));
        }
        let answer = self.run(Spec::Safe, Check::Invariant(WITHIN_INTEGER_RANGE))?;
        Ok(match answer.status {
            tlc::HOLDS => Ok(false),
            tlc::SAFETY => Ok(true),
            status => Err(not_answered(
                "whether a step was withheld at TLC's integers",
                status,
                &answer.output,
            )),
        })
    }

    /// Whether the search withheld a hand-off to a child (docs/adr/0214, the
    /// amendment of 2026-12-09, S25): `Ok(true)` where a run of
    /// [`WITHIN_HAND_OFFS`] found one, `Ok(false)` where it found none or
    /// the machine has no child, and why not where the run did not answer.
    fn hand_offs(&self) -> Result<Result<bool, String>, FormalError> {
        if self.written.children.is_empty() {
            return Ok(Ok(false));
        }
        let answer = self.run(Spec::Safe, Check::Invariant(WITHIN_HAND_OFFS))?;
        Ok(match answer.status {
            tlc::HOLDS => Ok(false),
            tlc::SAFETY => Ok(true),
            status => Err(not_answered(
                "whether a hand-off to a child was withheld",
                status,
                &answer.output,
            )),
        })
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

    /// The witness of a `<sce:possible>` that holds: the run TLC finds to
    /// break `unseen`, the invariant that its condition never holds; or why
    /// there is none.
    fn witness(&self, unseen: &str) -> Result<Result<RunTrace, String>, FormalError> {
        let answer = self.run(Spec::Safe, Check::Invariant(unseen))?;
        Ok(match answer.status {
            tlc::SAFETY => scenario_of(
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
            tlc::HOLDS => Err(
                "it is possible from every reachable state, and no run from the start reaches \
                 a state where it holds, which cannot both be"
                    .to_string(),
            ),
            status => Err(not_answered(
                "a run to a state where it holds",
                status,
                &answer.output,
            )),
        })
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

    /// What the run that judges `operator` as `judged` says of it, with the
    /// scenario of a violation; `holding` is what a run that holds is said
    /// to show.
    fn verdict(
        &self,
        judged: Judged,
        operator: &str,
        holding: &Verdict,
    ) -> Result<Verdict, FormalError> {
        self.judged_as(judged, operator, holding, true)
    }

    /// What the run that judges `operator` as `judged` says of it, a
    /// violation with TLC's account alone.
    fn judged(
        &self,
        judged: Judged,
        operator: &str,
        holding: &Verdict,
    ) -> Result<Verdict, FormalError> {
        self.judged_as(judged, operator, holding, false)
    }

    /// What the run that judges `operator` as `judged` says of it, with
    /// the scenario of a violation where `scenario` is asked.
    fn judged_as(
        &self,
        judged: Judged,
        operator: &str,
        holding: &Verdict,
        scenario: bool,
    ) -> Result<Verdict, FormalError> {
        Ok(match judged {
            Judged::Invariant | Judged::Temporal => {
                let (spec, check, violated) = if judged == Judged::Invariant {
                    (Spec::Safe, Check::Invariant(operator), tlc::SAFETY)
                } else {
                    (Spec::Live, Check::Property(operator), tlc::LIVENESS)
                };
                let answer = self.run(spec, check)?;
                let verdict = classify(&answer, violated, holding);
                if scenario {
                    self.read_scenario(verdict, &answer.output)
                } else {
                    verdict
                }
            }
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
                let verdict = classify(&answer, violated, holding);
                if scenario {
                    self.read_scenario(verdict, &answer.output)
                } else {
                    verdict
                }
            }
            Judged::Possible => {
                let (name, text) = self.written.possible_module(operator);
                let possible = super::models::possible_over(
                    self.tools,
                    self.sources,
                    (name.as_str(), text.as_str()),
                    &[],
                    &self.written.config(Spec::Possible, Check::Nothing),
                    self.resources,
                )?;
                possible_verdict(possible, holding)
            }
        })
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
/// of TLC's integers is read (`range`, [`Runner::integer_range`];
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

    /// Turns red if a judgement of the modules alone leaves out a root a run
    /// of the judge names: the properties module, or the module that carries
    /// the condition of a `<sce:possible>` or of one of its parts made
    /// stronger, each staged for its run alone beside the modules every run
    /// reads, as `super::models::possible_over` stages it.
    #[test]
    fn the_modules_read_alone_are_the_roots_the_runs_name() {
        let fixture = |name: &str| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/formal_properties")
                .join(name)
        };
        let documents = super::super::properties::read(
            &fixture("turnstile_properties.scxml"),
            &fixture("turnstile_exploration.scxml"),
            super::super::document_model::Reading::default(),
        )
        .expect("the fixture reads");
        let written = super::super::properties::write(&documents).expect("a module");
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
        assert_eq!(read.len(), 1 + operators.len());
        assert!(read.iter().all(|root| root.sources == sources));
        assert_eq!(read[0].module, written.module);
        assert!(read[0].beside.is_empty());
        assert_eq!(read[0].shown, format!("`m`: {}.tla", written.module));
        let carried = format!("{}Possible", written.module);
        for (root, operator) in read[1..].iter().zip(&operators) {
            assert_eq!(root.module, carried);
            assert_eq!(root.shown, format!("`m`: {carried}.tla over {operator}"));
            assert_eq!(
                root.beside,
                [(
                    format!("{carried}.tla"),
                    written.possible_module(operator).1
                )]
            );
            assert!(
                root.beside[0]
                    .1
                    .contains(&format!("EXTENDS {}\n", written.module)),
                "{}",
                root.beside[0].1
            );
        }
    }
}
