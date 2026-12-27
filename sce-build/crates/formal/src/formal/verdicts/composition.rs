// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of a deployment's properties by composition (docs/adr/0214,
//! D9): each machine judged alone by its own properties, each discharge the
//! deployment's properties name checked, and each guarantee of the
//! deployment said of the machine that keeps it with the discharges it
//! rests on.
//!
//! No product is searched, so no count of sessions and no most of a wire
//! bounds what is said: a guarantee that holds holds of the deployment at
//! every size of it, within the bounds each machine it rests on was judged
//! alone within, each named with its machine. What it rests on is the
//! machine that keeps it and, for each assumption of that machine a
//! discharge names, the machine whose guarantee discharges it, and so on
//! around a circle where the discharges make one.
//!
//! A guarantee of the deployment that reads several machines rests on the
//! guarantees of those machines its statement reads (docs/adr/0214, D13):
//! it holds where each of them holds as its machine was judged alone, every
//! discharge an assumption of those machines rests on stands, and the
//! statement that what they admit, at every count the wires allow, meets
//! it holds; it is not judged where one of those does not, the reason
//! named, and is vacuous where a part of it made stronger still follows.
//! One of progress rests besides on the first guarantee of progress of a
//! machine it reads through which the statement holds and that holds as its
//! machine was judged alone (docs/adr/0214, D18). An `<sce:step>` of several
//! machines rests on their guarantees as an `<sce:always>` does, its
//! statement ranging over each one's observation before its last too
//! (D19).
//!
//! A discharge stands where the guarantee implies the assumption of every
//! event its machine sends, the guarantee holds as its machine was judged
//! alone, and every macrostep of that machine ends. A discharge of an event
//! that keeps coming stands where every observation the guarantee admits
//! sends the receiver an event the assumption says keeps coming, the
//! guarantee holds alone, every macrostep of its machine ends, and the
//! channel between them is owed the delivery of what it holds
//! (docs/adr/0214, D14); over one that is not it does not stand, the key
//! its binding lacks named. Where one a guarantee rests on does not stand,
//! the guarantee is not judged, the discharge named. A guarantee its
//! machine breaks alone is not judged either: alone, a machine is given
//! every event its exploration names, and its peers may give it fewer, so
//! the run is none the deployment is known to have; the product at a cutoff
//! judges it.

use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::path::Path;

use super::{
    beyond_tlc, judge_written, not_answered, roots, stage_module, stage_modules, unheld, vacuous,
    Asked, PropertyVerdict, Verdict, MACROSTEPS_LINE,
};
use crate::formal::models::{read_roots, semantics_extend_apalache, ParseRoot, Parsed, Report};
use crate::formal::properties::composition::{
    self, By, Composition, Discharged, Joined, Kept, Placed, Through,
};
use crate::formal::properties::deployment::Documents;
use crate::formal::properties::Strengthened;
use crate::formal::run_store::{self, RunStore};
use crate::formal::{progress, tlc, toolchain, FormalError, WorkDir};

/// One machine of the deployment as it was judged alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alone {
    /// The machine's name in the deployment.
    pub name: String,
    /// The `sce:req` of each guarantee of the deployment's properties it
    /// keeps: its judgement holds their verdicts after its own.
    pub placed: Vec<String>,
    pub judgement: super::Judgement,
}

impl Alone {
    /// The verdicts of the guarantees the machine's own properties state.
    fn own(&self) -> Vec<PropertyVerdict> {
        self.judgement
            .verdicts
            .iter()
            .filter(|verdict| !self.placed.contains(&verdict.req))
            .cloned()
            .collect()
    }

    /// Each line of the machine's judgement that is not that it holds, the
    /// machine named: whether every macrostep ends, what the environment
    /// that waits brings, and each guarantee of its own.
    fn unheld(&self) -> Vec<String> {
        let judgement = &self.judgement;
        let mut lines = Vec::new();
        if !judgement.macrosteps.holds() {
            lines.push(format!("{MACROSTEPS_LINE}: {}", judgement.macrosteps));
        }
        for (line, verdict) in judgement.machine_verdicts() {
            if !verdict.holds() {
                lines.push(format!("{line}: {verdict}"));
            }
        }
        lines.extend(unheld(&self.own()));
        lines
            .into_iter()
            .map(|line| format!("`{}`: {line}", self.name))
            .collect()
    }

    /// Write the machine's judgement alone, the machine named on each line.
    fn report(&self, report: &mut Report<'_>) {
        let judgement = &self.judgement;
        (report.out)(&format!(
            "`{}`: {MACROSTEPS_LINE}: {}",
            self.name, judgement.macrosteps
        ));
        for (line, verdict) in judgement.machine_verdicts() {
            (report.out)(&format!("`{}`: {line}: {verdict}", self.name));
            if let Verdict::Violated { run, .. } = verdict {
                (report.detail)(run);
            }
        }
        for verdict in self.own() {
            (report.out)(&format!("`{}`: {verdict}", self.name));
            if let Verdict::Violated { run, .. } = &verdict.verdict {
                (report.detail)(run);
            }
        }
        for unexplored in &judgement.unexplored_members {
            (report.out)(&format!("`{}`: {unexplored}", self.name));
        }
    }
}

/// What became of an assumption a discharge names, for one machine that
/// sends its machine events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discharge {
    /// The `sce:req` of the assumption, and the machine that assumes it by
    /// its name and its place among the members.
    pub assume: String,
    pub of: String,
    pub at: usize,
    /// The machine that sends, by its name, and its place among the members
    /// where it is one.
    pub from: String,
    pub member: Option<usize>,
    /// The `sce:req` of the guarantee of the sender a discharge names; none
    /// where the document names none for it.
    pub by: Option<String>,
    /// Why the assumption does not stand discharged for the sender; none
    /// where it does.
    pub fails: Option<String>,
}

impl std::fmt::Display for Discharge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let named = match &self.by {
            Some(by) => format!(
                "`{}` of `{}` by `{by}` of `{}`",
                self.assume, self.of, self.from
            ),
            None => format!("`{}` of `{}` for `{}`", self.assume, self.of, self.from),
        };
        match (&self.fails, &self.by) {
            (Some(why), _) => write!(f, "not discharged: {named}: {why}"),
            (None, Some(_)) => write!(f, "discharged: {named}"),
            (None, None) => write!(
                f,
                "discharged: {named}, whose document sends it no event the assumption excludes"
            ),
        }
    }
}

/// A judgement of a deployment's properties by composition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judgement {
    /// Each member as it was judged alone, in the order the exploration
    /// names them.
    pub members: Vec<Alone>,
    /// Each assumption a discharge names, for each machine that sends its
    /// machine events.
    pub discharges: Vec<Discharge>,
    /// Each guarantee of the deployment's properties, in document order.
    pub verdicts: Vec<PropertyVerdict>,
}

impl Judgement {
    /// Why the judgement is not that every property holds, as the diagnostic
    /// the judge leaves through, or `None` where each holds: a line of a
    /// machine's own judgement that does not hold, a discharge that does not
    /// stand, and a guarantee of the deployment violated or not judged are
    /// `formal/verdict`; where there is none, a vacuous property is
    /// `formal/property-refused`. `document` names the properties document.
    pub fn failure(&self, document: &str) -> Option<FormalError> {
        let mut failures: Vec<String> = self.members.iter().flat_map(Alone::unheld).collect();
        failures.extend(
            self.discharges
                .iter()
                .filter(|discharge| discharge.fails.is_some())
                .map(Discharge::to_string),
        );
        failures.extend(unheld(&self.verdicts));
        if !failures.is_empty() {
            let alone: usize = self
                .members
                .iter()
                .map(|member| member.judgement.verdicts.len() + 1)
                .sum();
            return Some(FormalError::Verdict {
                manifest: document.to_string(),
                runs: alone + self.discharges.len(),
                failures,
            });
        }
        let mut refused: Vec<String> = self
            .members
            .iter()
            .flat_map(|member| {
                vacuous(&member.own())
                    .into_iter()
                    .map(move |line| format!("`{}`: {line}", member.name))
            })
            .collect();
        refused.extend(vacuous(&self.verdicts));
        (!refused.is_empty()).then(|| FormalError::PropertyRefused {
            document: document.to_string(),
            refusals: refused,
        })
    }
}

/// Why a guarantee its machine breaks alone is not judged of the deployment.
const BROKEN_ALONE: &str =
    "breaks it judged alone, where it is given every event its exploration names: its peers \
     may give it fewer, so the run is none the deployment is known to have, and the product \
     at a cutoff (<sce:wire most>) judges it";

/// Judge every guarantee of `documents`, the properties of a deployment, by
/// composition with the pinned TLC, `resources` the processors and memory
/// each run is given, and write what each is said to be. Each machine is
/// judged alone with `at_once` of the searches it plans made at the same
/// time (docs/adr/0115, D15, "Searches made at once"). Each run is read from
/// `stored`, the store of runs, where it is given and holds the run
/// (docs/adr/0230): a run of a machine is keyed by what that machine's
/// judgement reads, so a machine whose documents did not move is judged of
/// the answers its runs gave before. Each machine's judgement names the judge
/// by `generator`, the digest of its generator's sources.
pub fn judge(
    generator: &str,
    documents: &Documents,
    resources: tlc::Resources,
    at_once: NonZeroUsize,
    stored: Option<&RunStore>,
    report_to: &mut Report<'_>,
) -> Result<Judgement, FormalError> {
    let written = composition::write(documents)?;
    let mut members = Vec::with_capacity(written.members.len());
    let count = written.members.len();
    for (at, member) in written.members.iter().enumerate() {
        // The machine's own lines are written with its name once it is
        // judged.
        let mut quiet = |_: &str| {};
        let mut silent = |_: &str| {};
        let _step = progress::step(format!("member {} of {count}, {}", at + 1, member.name));
        let judgement = judge_written(
            generator,
            &member.documents,
            &member.written,
            resources,
            Asked {
                coverage: false,
                at_once,
                stored,
            },
            &mut Report {
                out: &mut quiet,
                detail: &mut silent,
            },
        )?;
        let alone = Alone {
            name: member.name.clone(),
            placed: member.placed.clone(),
            judgement,
        };
        alone.report(report_to);
        members.push(alone);
    }

    let mut discharges = Vec::new();
    // For each member, the assumptions a discharge names that still exclude
    // an event of what is outside the deployment.
    let mut outside: Vec<Vec<String>> = vec![Vec::new(); members.len()];
    // The module of the discharges is run where it states a discharge or a
    // guarantee of several machines. It extends the value modules, whose
    // values are the pinned Apalache's (docs/adr/0156, D17), so TLC is given
    // its standard modules.
    let runs = !written.assumptions.is_empty()
        || written
            .guarantees
            .iter()
            .any(|kept| matches!(kept, Kept::Joined(_)));
    let staged = if runs {
        let admitted = tlc::Admitted::pinned(&toolchain::pinned(), semantics_extend_apalache())?;
        let stage = WorkDir::new("properties")?;
        stage_module(stage.path(), &written.module, &written.text)?;
        Some((admitted, stage))
    } else {
        None
    };
    let runner = staged.as_ref().map(|(admitted, stage)| Runner {
        tools: admitted.tools(),
        sources: stage.path(),
        written: &written,
        resources,
        stored,
    });
    if let Some(runner) = &runner {
        for assumption in &written.assumptions {
            let of = &members[assumption.of].name;
            for sender in &assumption.senders {
                let (by, fails) = match &sender.by {
                    By::Guarantee { by, obligation } => {
                        let (asked, unmet) = implication(assumption, by, &sender.name, of);
                        let implied = runner.holds(obligation, &asked)?;
                        let fails = match implied {
                            Err(why) => Some(why),
                            Ok(false) => Some(unmet),
                            Ok(true) => sender
                                .member
                                .and_then(|member| unkept(&members[member], by)),
                        };
                        (Some(by.clone()), fails)
                    }
                    By::Document { obligation } => {
                        let silent = runner.holds(
                            obligation,
                            &format!(
                                "whether `{}` sends `{of}` an event `{}` excludes",
                                sender.name, assumption.req
                            ),
                        )?;
                        let fails = match silent {
                            Err(why) => Some(why),
                            Ok(false) => Some(format!(
                                "`{}` sends `{of}` an event the assumption excludes, and no \
                                 discharge names a guarantee of `{}`",
                                sender.name, sender.name
                            )),
                            Ok(true) => None,
                        };
                        (None, fails)
                    }
                    By::Nothing { why } => (None, Some(why.clone())),
                    By::Unpromised { by, why } => (Some(by.clone()), Some(why.clone())),
                };
                let discharge = Discharge {
                    assume: assumption.req.clone(),
                    of: of.clone(),
                    at: assumption.of,
                    from: sender.name.clone(),
                    member: sender.member,
                    by,
                    fails,
                };
                (report_to.out)(&discharge.to_string());
                discharges.push(discharge);
            }
            // An event that keeps coming is assumed of no event from outside.
            let Some(outside_operator) = &assumption.outside else {
                continue;
            };
            let excluded = runner.holds(
                outside_operator,
                &format!(
                    "whether `{}` of `{of}` excludes an event no member sends",
                    assumption.req
                ),
            )?;
            match excluded {
                Ok(true) => {}
                Ok(false) => outside[assumption.of].push(assumption.req.clone()),
                // Not answered, it is still listed as assumed.
                Err(why) => {
                    (report_to.detail)(&why);
                    outside[assumption.of].push(assumption.req.clone());
                }
            }
        }
    }

    // What each member still assumes: what no discharge names, and what one
    // names that excludes an event of what is outside the deployment.
    let residual: Vec<Vec<String>> = written
        .members
        .iter()
        .enumerate()
        .map(|(at, member)| {
            member
                .written
                .assumptions
                .iter()
                .filter(|req| {
                    let named = written
                        .assumptions
                        .iter()
                        .any(|assumption| assumption.of == at && assumption.req == **req);
                    !named || outside[at].contains(req)
                })
                .cloned()
                .collect()
        })
        .collect();
    for (alone, assumed) in members.iter().zip(&residual) {
        if !assumed.is_empty() {
            (report_to.out)(&format!(
                "`{}`: assumed and not discharged: {}",
                alone.name,
                assumed.join(", ")
            ));
        }
    }

    let mut verdicts = Vec::with_capacity(written.guarantees.len());
    for guarantee in &written.guarantees {
        let (verdict, rests_on, run) = match guarantee {
            Kept::Alone(placed) => {
                let reach = reach(&written.assumptions, placed.member);
                let (verdict, rests_on) = said(placed, &members, &discharges, &residual, &reach);
                let run = match kept(&members[placed.member], &placed.req) {
                    Some(Verdict::Violated { run, .. }) => Some(run.as_str()),
                    _ => None,
                };
                (verdict, rests_on, run)
            }
            Kept::Joined(joined) => {
                let reach: BTreeSet<usize> = joined
                    .members
                    .iter()
                    .flat_map(|member| reach(&written.assumptions, *member))
                    .collect();
                let answered = match (unstood(joined, &members, &discharges, &reach), &runner) {
                    (Some(why), _) => Answered::Unjudged(why),
                    (None, Some(runner)) => runner.implied(joined, &members)?,
                    // The module is staged wherever it states a guarantee of
                    // several machines, so this is never reached.
                    (None, None) => Answered::Unjudged(
                        "the module of the discharges was not staged".to_string(),
                    ),
                };
                let (verdict, rests_on) =
                    together(joined, &members, &discharges, &residual, &reach, answered);
                (verdict, rests_on, None)
            }
        };
        let judged = PropertyVerdict {
            req: guarantee.req().to_string(),
            form: guarantee.form().to_string(),
            verdict,
            witness: None,
        };
        (report_to.out)(&judged.to_string());
        if let Some(rests_on) = rests_on {
            (report_to.out)(&rests_on);
        }
        if let Some(run) = run {
            (report_to.detail)(run);
        }
        verdicts.push(judged);
    }
    Ok(Judgement {
        members,
        discharges,
        verdicts,
    })
}

/// The verdict of the guarantee `req` as the machine `alone` was judged of
/// it, or none where it was not.
fn kept<'a>(alone: &'a Alone, req: &str) -> Option<&'a Verdict> {
    alone
        .judgement
        .verdicts
        .iter()
        .find(|verdict| verdict.req == req)
        .map(|verdict| &verdict.verdict)
}

/// What a guarantee of the deployment is said to be, and the line that says
/// what it rests on where it holds: as its machine keeps it alone where
/// every discharge of an assumption of a member it rests on (`reach`)
/// stands, not judged where one does not or where its machine breaks it
/// alone, and as its machine was judged of it otherwise.
fn said(
    placed: &Placed,
    members: &[Alone],
    discharges: &[Discharge],
    residual: &[Vec<String>],
    reach: &BTreeSet<usize>,
) -> (Verdict, Option<String>) {
    let alone = &members[placed.member];
    match kept(alone, &placed.req) {
        None => (
            Verdict::NotJudged {
                why: format!("`{}` was not judged of it", alone.name),
            },
            None,
        ),
        Some(held) if held.holds() => {
            let failed: Vec<String> = discharges
                .iter()
                .filter(|discharge| reach.contains(&discharge.at) && discharge.fails.is_some())
                .map(Discharge::to_string)
                .collect();
            if !failed.is_empty() {
                return (
                    Verdict::NotJudged {
                        why: format!(
                            "`{}` keeps it under what it assumes of its peers, and what it rests \
                             on does not stand: {}",
                            alone.name,
                            failed.join("; ")
                        ),
                    },
                    None,
                );
            }
            let bounds = bounds(
                &[(placed.member, placed.req.as_str())],
                members,
                discharges,
                reach,
            );
            let verdict = if bounds.is_empty() {
                Verdict::HoldsOfTheWholeSpace
            } else {
                Verdict::HoldsWithin { bounds }
            };
            (
                verdict,
                Some(resting(
                    &placed.req,
                    format!("`{}` keeps it judged alone", alone.name),
                    members,
                    discharges,
                    residual,
                    reach,
                )),
            )
        }
        Some(Verdict::Violated { .. }) => (
            Verdict::NotJudged {
                why: format!("`{}` {BROKEN_ALONE}", alone.name),
            },
            None,
        ),
        Some(other) => (other.clone(), None),
    }
}

/// What the run of the obligation of a discharge of `assumption`, of the
/// machine `of`, by the guarantee `by` of `sender` asks, and why the
/// discharge does not stand where the obligation does not hold: of a
/// condition each event that comes meets, that the guarantee admits no send
/// of an event it excludes; of an event that keeps coming, that every
/// macrostep the guarantee admits sends one (docs/adr/0214, D9 and D14).
fn implication(assumption: &Discharged, by: &str, sender: &str, of: &str) -> (String, String) {
    let req = &assumption.req;
    if assumption.progress {
        (
            format!(
                "whether `{by}` of `{sender}` keeps sending `{of}` an event `{req}` says keeps \
                 coming"
            ),
            format!(
                "`{by}` admits a macrostep whose sends bring `{of}` no event `{req}` says keeps \
                 coming"
            ),
        )
    } else {
        (
            format!("whether `{by}` of `{sender}` implies `{req}` of `{of}`"),
            format!("`{by}` admits a send of an event `{req}` excludes"),
        )
    }
}

/// Why the guarantee `by` of the machine `alone` discharges nothing as the
/// machine was judged, or none where it does: the guarantee holds of every
/// observation, and every send the machine tells stands in one, since every
/// macrostep ends.
fn unkept(alone: &Alone, by: &str) -> Option<String> {
    let judgement = &alone.judgement;
    if !judgement.macrosteps.holds() {
        return Some(format!(
            "`{}`: {MACROSTEPS_LINE}: {}, and a send told in a macrostep that does not end \
             stands in no observation",
            alone.name, judgement.macrosteps
        ));
    }
    match judgement.verdicts.iter().find(|verdict| verdict.req == by) {
        Some(verdict) if verdict.verdict.holds() => None,
        Some(verdict) => Some(format!("`{}`: {verdict}", alone.name)),
        None => Some(format!("`{by}` was not judged of `{}`", alone.name)),
    }
}

/// The members a guarantee the member at `start` keeps rests on, by their
/// places: that member, and for each of `assumptions`, those a discharge
/// names, that is of a member among them, each member whose guarantee
/// discharges it.
fn reach(assumptions: &[Discharged], start: usize) -> BTreeSet<usize> {
    let mut reached = BTreeSet::from([start]);
    let mut frontier = vec![start];
    while let Some(at) = frontier.pop() {
        for assumption in assumptions.iter().filter(|known| known.of == at) {
            for sender in &assumption.senders {
                if let (Some(member), By::Guarantee { .. }) = (sender.member, &sender.by) {
                    if reached.insert(member) {
                        frontier.push(member);
                    }
                }
            }
        }
    }
    reached
}

/// The bounds a guarantee that holds by composition holds within: for each
/// member it rests on (`reach`), the bounds its own judgement reached where
/// it judged that every macrostep ends, each guarantee of the member `read`
/// names (the guarantee itself where the member keeps it alone, or the
/// guarantees a statement of several members rests on), and each guarantee
/// of the member that discharges an assumption the guarantee rests on; each
/// named with its member, once.
fn bounds(
    read: &[(usize, &str)],
    members: &[Alone],
    discharges: &[Discharge],
    reach: &BTreeSet<usize>,
) -> Vec<String> {
    let mut bounds = Vec::new();
    for at in reach {
        let alone = &members[*at];
        let mut held = vec![&alone.judgement.macrosteps];
        for verdict in &alone.judgement.verdicts {
            let discharging = discharges.iter().any(|discharge| {
                discharge.member == Some(*at)
                    && reach.contains(&discharge.at)
                    && discharge.by.as_deref() == Some(verdict.req.as_str())
            });
            let named = read
                .iter()
                .any(|(member, req)| member == at && *req == verdict.req);
            if discharging || named {
                held.push(&verdict.verdict);
            }
        }
        for verdict in held {
            if let Verdict::HoldsWithin { bounds: reached } = verdict {
                for bound in reached {
                    let said = format!("`{}`: {bound}", alone.name);
                    if !bounds.contains(&said) {
                        bounds.push(said);
                    }
                }
            }
        }
    }
    bounds
}

/// The line that says what the guarantee `req` that holds by composition
/// rests on: what keeps it (`kept`), each discharge of an assumption of a
/// member it rests on (`reach`), and what those members still assume
/// (`residual`).
fn resting(
    req: &str,
    kept: String,
    members: &[Alone],
    discharges: &[Discharge],
    residual: &[Vec<String>],
    reach: &BTreeSet<usize>,
) -> String {
    let mut parts = vec![kept];
    for discharge in discharges
        .iter()
        .filter(|discharge| reach.contains(&discharge.at))
    {
        parts.push(discharge.to_string());
    }
    for at in reach {
        if !residual[*at].is_empty() {
            parts.push(format!(
                "`{}` assumes and nothing discharges {}",
                members[*at].name,
                residual[*at].join(", ")
            ));
        }
    }
    format!(
        "{req}: holds of the deployment at every size of it, by composition: {}",
        parts.join("; ")
    )
}

/// What the runs of the statement that a guarantee of several machines
/// holds where their guarantees hold answered (docs/adr/0214, D13).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Answered<'a> {
    /// It holds, and no part of the guarantee made stronger still follows;
    /// of a guarantee of progress, through the guarantee of progress of a
    /// member named (docs/adr/0214, D18).
    Holds(Option<&'a Through>),
    /// It holds, and so does the guarantee with this part made stronger.
    Vacuous(&'a Strengthened),
    /// What the members' guarantees admit, at some count the wires allow,
    /// does not meet the guarantee.
    Unmet,
    /// It was not judged, for the reason given.
    Unjudged(String),
}

/// Why the guarantee of several machines `joined` is not judged before any
/// run, or none: a guarantee its statement rests on that does not hold as
/// its machine was judged alone, or a discharge of an assumption of a
/// member it rests on (`reach`) that does not stand.
fn unstood(
    joined: &Joined,
    members: &[Alone],
    discharges: &[Discharge],
    reach: &BTreeSet<usize>,
) -> Option<String> {
    let unheld: Vec<String> = joined
        .premises
        .iter()
        .filter_map(|(at, req)| not_held_alone(&members[*at], req))
        .collect();
    if !unheld.is_empty() {
        return Some(format!(
            "it rests on what does not hold: {}",
            unheld.join("; ")
        ));
    }
    let failed: Vec<String> = discharges
        .iter()
        .filter(|discharge| reach.contains(&discharge.at) && discharge.fails.is_some())
        .map(Discharge::to_string)
        .collect();
    (!failed.is_empty()).then(|| {
        format!(
            "the machines it reads keep their guarantees under what they assume of their \
             peers, and what it rests on does not stand: {}",
            failed.join("; ")
        )
    })
}

/// Why the guarantee `req` of `alone` does not hold as its machine was
/// judged alone, or none where it does.
fn not_held_alone(alone: &Alone, req: &str) -> Option<String> {
    match alone
        .judgement
        .verdicts
        .iter()
        .find(|verdict| verdict.req == req)
    {
        Some(verdict) if verdict.verdict.holds() => None,
        Some(verdict) => Some(format!("`{}`: {verdict}", alone.name)),
        None => Some(format!("`{req}` was not judged of `{}`", alone.name)),
    }
}

/// What keeps the guarantee of several machines `joined`, as the line that
/// says what it rests on begins: each member it reads with the guarantees
/// of it the statement rests on, the guarantee of progress `through` among
/// them where it rests on one (docs/adr/0214, D18).
fn joined_by(joined: &Joined, through: Option<&Through>, members: &[Alone]) -> String {
    let mut kept: Vec<String> = Vec::new();
    for at in &joined.members {
        let reqs: Vec<&str> = joined
            .premises
            .iter()
            .filter(|(member, _)| member == at)
            .map(|(_, req)| req.as_str())
            .chain(
                through
                    .filter(|through| through.member == *at)
                    .map(|through| through.req.as_str()),
            )
            .collect();
        if !reqs.is_empty() {
            kept.push(format!("`{}` keeps {}", members[*at].name, reqs.join(", ")));
        }
    }
    if kept.is_empty() {
        "what the wires allow implies it, with no guarantee of the machines it reads".to_string()
    } else {
        format!(
            "{} judged alone, which imply it at every count the wires allow",
            kept.join(" and ")
        )
    }
}

/// What the guarantee of several machines `joined` is said to be, and the
/// line that says what it rests on where it holds (docs/adr/0214, D13): as
/// the runs of its statement `answered`, holding within the bounds of each
/// member it rests on (`reach`).
fn together(
    joined: &Joined,
    members: &[Alone],
    discharges: &[Discharge],
    residual: &[Vec<String>],
    reach: &BTreeSet<usize>,
    answered: Answered<'_>,
) -> (Verdict, Option<String>) {
    match answered {
        Answered::Unjudged(why) => (Verdict::NotJudged { why }, None),
        // docs/adr/0214, D18.
        Answered::Unmet if matches!(joined.form, "recurs" | "leads-to") => (
            Verdict::NotJudged {
                why: format!(
                    "no guarantee of progress of the machines it reads ({}) implies it with the \
                     guarantees it rests on ({}) at every count the wires allow, which a \
                     guarantee of progress of several machines holds by composition only where \
                     one does: the product judges it at a cutoff (<sce:wire most>)",
                    through_named(joined, members),
                    rested_on(joined, members)
                ),
            },
            None,
        ),
        Answered::Unmet => (
            Verdict::NotJudged {
                why: format!(
                    "the guarantees it rests on ({}) do not imply it at every count the wires \
                     allow, which a guarantee of several machines holds by composition only \
                     where they do: the product judges it at a cutoff (<sce:wire most>)",
                    rested_on(joined, members)
                ),
            },
            None,
        ),
        Answered::Vacuous(stronger) => (
            Verdict::Vacuous {
                part: stronger.part.clone(),
                by: stronger.by,
            },
            None,
        ),
        Answered::Holds(through) => {
            let read: Vec<(usize, &str)> = joined
                .premises
                .iter()
                .map(|(at, req)| (*at, req.as_str()))
                .chain(through.map(|through| (through.member, through.req.as_str())))
                .collect();
            let bounds = bounds(&read, members, discharges, reach);
            let verdict = if bounds.is_empty() {
                Verdict::HoldsOfTheWholeSpace
            } else {
                Verdict::HoldsWithin { bounds }
            };
            (
                verdict,
                Some(resting(
                    &joined.req,
                    joined_by(joined, through, members),
                    members,
                    discharges,
                    residual,
                    reach,
                )),
            )
        }
    }
}

/// The guarantees the statement of `joined` rests on, as a verdict that
/// they do not imply it names them: each with its member, or none.
fn rested_on(joined: &Joined, members: &[Alone]) -> String {
    if joined.premises.is_empty() {
        return "none".to_string();
    }
    let named: Vec<String> = joined
        .premises
        .iter()
        .map(|(at, req)| format!("`{req}` of `{}`", members[*at].name))
        .collect();
    named.join(", ")
}

/// Read every module a judgement of `documents` by composition reads with
/// SANY alone, and make no run: each member's modules as its judgement alone
/// stages them, each root a run of it names ([`roots`]), its lines begun
/// with the member's name, and the module of the discharges where a
/// discharge is named, each read in a process of its own and judged from
/// SANY's report; refused as a member's judgement is where its model writes
/// a literal TLC cannot hold.
pub fn parse(
    documents: &Documents,
    resources: tlc::Resources,
    report_to: &mut Report<'_>,
) -> Result<Parsed, FormalError> {
    let written = composition::write(documents)?;
    let admitted = tlc::Admitted::pinned(&toolchain::pinned(), semantics_extend_apalache())?;
    for member in &written.members {
        if let Some(refused) = beyond_tlc(&member.written.module, &member.written.machine) {
            return Err(refused);
        }
    }
    let mut stages = Vec::with_capacity(written.members.len());
    for member in &written.members {
        let stage = WorkDir::new("properties")?;
        stage_modules(stage.path(), &member.written)?;
        stages.push(stage);
    }
    let discharges = if written.assumptions.is_empty() {
        None
    } else {
        let stage = WorkDir::new("properties")?;
        stage_module(stage.path(), &written.module, &written.text)?;
        Some(stage)
    };
    let mut read = Vec::new();
    for (member, stage) in written.members.iter().zip(&stages) {
        read.extend(roots(
            stage.path(),
            &member.written,
            &format!("`{}`: ", member.name),
        ));
    }
    if let Some(stage) = &discharges {
        read.push(ParseRoot {
            sources: stage.path(),
            module: written.module.clone(),
            beside: Vec::new(),
            shown: format!("{}.tla", written.module),
        });
    }
    read_roots(admitted.tools(), &read, resources, report_to)
}

/// The guarantees of progress of the members that a statement of the
/// guarantee of progress of several machines `joined` may rest on, as a
/// verdict that none implies it names them: each with its member, or none
/// (docs/adr/0214, D18).
fn through_named(joined: &Joined, members: &[Alone]) -> String {
    if joined.through.is_empty() {
        return "none".to_string();
    }
    let named: Vec<String> = joined
        .through
        .iter()
        .map(|through| format!("`{}` of `{}`", through.req, members[through.member].name))
        .collect();
    named.join(", ")
}

/// The runs of the module of the discharges, staged once, each read from
/// `stored`, the store of runs, where it is given and holds the run.
struct Runner<'a> {
    tools: tlc::Tools<'a>,
    sources: &'a Path,
    written: &'a Composition,
    resources: tlc::Resources,
    stored: Option<&'a RunStore>,
}

impl Runner<'_> {
    /// What the runs of the statement that the guarantee of several
    /// machines `joined` holds where their guarantees hold answer: whether
    /// it holds, and where it does, the first of its stronger forms that
    /// holds too (docs/adr/0115, D15). Of a guarantee of progress, it holds
    /// through the first guarantee of progress of a member through which
    /// the statement holds and that holds as its machine, among `members`,
    /// was judged alone (docs/adr/0214, D18).
    fn implied<'j>(
        &self,
        joined: &'j Joined,
        members: &[Alone],
    ) -> Result<Answered<'j>, FormalError> {
        let what = format!("whether the guarantees `{}` rests on imply it", joined.req);
        match self.holds(&joined.obligation, &what)? {
            Err(why) => return Ok(Answered::Unjudged(why)),
            Ok(false) => return Ok(Answered::Unmet),
            Ok(true) => {}
        }
        let mut rests = None;
        if !joined.through.is_empty() {
            let mut unheld = Vec::new();
            for through in &joined.through {
                let alone = &members[through.member];
                let what = format!(
                    "whether `{}` of `{}` implies `{}`",
                    through.req, alone.name, joined.req
                );
                match self.holds(&through.obligation, &what)? {
                    Err(why) => return Ok(Answered::Unjudged(why)),
                    Ok(false) => continue,
                    Ok(true) => {}
                }
                match not_held_alone(alone, &through.req) {
                    None => {
                        rests = Some(through);
                        break;
                    }
                    Some(why) => unheld.push(why),
                }
            }
            if rests.is_none() {
                return Ok(if unheld.is_empty() {
                    Answered::Unmet
                } else {
                    Answered::Unjudged(format!(
                        "it rests on what does not hold: {}",
                        unheld.join("; ")
                    ))
                });
            }
        }
        for stronger in &joined.strengthened {
            let what = format!(
                "whether the guarantees `{}` rests on imply it with `{}` made stronger",
                joined.req, stronger.part
            );
            if let Ok(true) = self.holds(&stronger.operator, &what)? {
                return Ok(Answered::Vacuous(stronger));
            }
        }
        Ok(Answered::Holds(rests))
    }

    /// Whether `invariant` of the module of the discharges holds, or why
    /// the run did not answer `what` it was to decide.
    fn holds(&self, invariant: &str, what: &str) -> Result<Result<bool, String>, FormalError> {
        let module = &self.written.module;
        let config_name = format!("{module}.cfg");
        let answer = run_store::answer(
            self.stored,
            &tlc::Run {
                tools: self.tools,
                sources: self.sources,
                module,
                config_name: &config_name,
                config_text: &self.written.config(invariant),
                extra: &[],
                resources: self.resources,
                graph: tlc::Graph::Unasked,
            },
        )?;
        Ok(match answer.status {
            tlc::HOLDS => Ok(true),
            tlc::SAFETY => Ok(false),
            status => Err(not_answered(what, status, &answer.output)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::properties::composition::Sender;
    use crate::formal::verdicts::{Digests, RECORD, VERSION};

    const MOST: &str = "the most events from outside (2)";
    const DATA: &str = "the data of the event `post.revoke` the exploration names (1)";

    fn within(bounds: &[&str]) -> Verdict {
        Verdict::HoldsWithin {
            bounds: bounds.iter().map(|bound| (*bound).to_string()).collect(),
        }
    }

    fn violated() -> Verdict {
        Verdict::Violated {
            run: "Error: Invariant Guarantee1 is violated.".to_string(),
            scenario: None,
        }
    }

    /// The machine `name` as it was judged alone: whether every macrostep
    /// ends, and each guarantee in `verdicts`, those in `placed` being the
    /// deployment's.
    fn alone(
        name: &str,
        placed: &[&str],
        macrosteps: Verdict,
        verdicts: Vec<(&str, Verdict)>,
    ) -> Alone {
        Alone {
            name: name.to_string(),
            placed: placed.iter().map(|req| (*req).to_string()).collect(),
            judgement: crate::formal::verdicts::Judgement {
                record: RECORD.to_string(),
                v: VERSION,
                generator: "0".repeat(64),
                digests: Digests {
                    machine: "a".repeat(64),
                    properties: "b".repeat(64),
                    exploration: "c".repeat(64),
                    tool: "d".repeat(64),
                },
                macrosteps,
                settles: None,
                capacities: None,
                not_discharged: Vec::new(),
                invariants: Vec::new(),
                verdicts: verdicts
                    .into_iter()
                    .map(|(req, verdict)| PropertyVerdict {
                        req: req.to_string(),
                        form: "always".to_string(),
                        verdict,
                        witness: None,
                    })
                    .collect(),
                coverage: None,
                unexplored_members: Vec::new(),
            },
        }
    }

    /// The post, the gate and the bell of the yard, each as it holds alone.
    fn yard() -> Vec<Alone> {
        vec![
            alone(
                "post",
                &["GUARD-1"],
                within(&[MOST, DATA]),
                vec![
                    ("POST-1", within(&[MOST, DATA])),
                    ("GUARD-1", within(&[MOST, DATA])),
                ],
            ),
            alone(
                "gate",
                &["GUARD-2"],
                within(&[MOST]),
                vec![("GATE-1", within(&[MOST])), ("GUARD-2", within(&[MOST]))],
            ),
            alone(
                "bell",
                &["GUARD-3"],
                within(&["the most events from outside (1)"]),
                vec![("GUARD-3", Verdict::HoldsOfTheWholeSpace)],
            ),
        ]
    }

    fn sender(name: &str, member: usize, by: Option<&str>) -> Sender {
        Sender {
            name: name.to_string(),
            member: Some(member),
            by: match by {
                Some(by) => By::Guarantee {
                    by: by.to_string(),
                    obligation: "Discharge".to_string(),
                },
                None => By::Document {
                    obligation: "Silent".to_string(),
                },
            },
        }
    }

    /// The assumptions the yard's discharges name: the post's of the gate,
    /// and the gate's of the post and of the bell.
    fn assumed() -> Vec<Discharged> {
        vec![
            Discharged {
                req: "POST-ENV-1".to_string(),
                of: 0,
                senders: vec![sender("gate", 1, Some("GATE-1"))],
                outside: Some("Outside1".to_string()),
                progress: false,
            },
            Discharged {
                req: "GATE-ENV-1".to_string(),
                of: 1,
                senders: vec![sender("post", 0, Some("POST-1")), sender("bell", 2, None)],
                outside: Some("Outside2".to_string()),
                progress: false,
            },
        ]
    }

    fn discharge(
        assume: &str,
        of: (&str, usize),
        from: (&str, usize),
        by: Option<&str>,
    ) -> Discharge {
        Discharge {
            assume: assume.to_string(),
            of: of.0.to_string(),
            at: of.1,
            from: from.0.to_string(),
            member: Some(from.1),
            by: by.map(str::to_string),
            fails: None,
        }
    }

    /// The yard's discharges, each standing.
    fn discharged() -> Vec<Discharge> {
        vec![
            discharge("POST-ENV-1", ("post", 0), ("gate", 1), Some("GATE-1")),
            discharge("GATE-ENV-1", ("gate", 1), ("post", 0), Some("POST-1")),
            discharge("GATE-ENV-1", ("gate", 1), ("bell", 2), None),
        ]
    }

    fn placed(req: &str, member: usize) -> Placed {
        Placed {
            req: req.to_string(),
            form: "always",
            member,
        }
    }

    const POST_DISCHARGED: &str = "discharged: `POST-ENV-1` of `post` by `GATE-1` of `gate`";
    const GATE_DISCHARGED: &str = "discharged: `GATE-ENV-1` of `gate` by `POST-1` of `post`";
    const BELL_DISCHARGED: &str = "discharged: `GATE-ENV-1` of `gate` for `bell`, whose document \
                                   sends it no event the assumption excludes";

    /// docs/adr/0214, D9: a discharge is said as discharged by the guarantee
    /// named for its sender, or for a sender no discharge names a guarantee
    /// of, and as not discharged with the reason. Turns red if a discharge
    /// that fails is said to stand, or the machines of one are said the
    /// other way round.
    #[test]
    fn a_discharge_is_said_with_what_discharges_it() {
        let said: Vec<String> = discharged().iter().map(Discharge::to_string).collect();
        assert_eq!(said, [POST_DISCHARGED, GATE_DISCHARGED, BELL_DISCHARGED]);
        let mut failing = discharged();
        failing[1].fails =
            Some("`POST-1` admits a send of an event `GATE-ENV-1` excludes".to_string());
        failing[2].fails = Some("`bell` sends `gate` an event the assumption excludes".to_string());
        assert_eq!(
            failing[1].to_string(),
            "not discharged: `GATE-ENV-1` of `gate` by `POST-1` of `post`: `POST-1` admits a \
             send of an event `GATE-ENV-1` excludes"
        );
        assert_eq!(
            failing[2].to_string(),
            "not discharged: `GATE-ENV-1` of `gate` for `bell`: `bell` sends `gate` an event the \
             assumption excludes"
        );
    }

    /// docs/adr/0214, D9: a guarantee rests on the machine that keeps it
    /// and, around each discharge of an assumption of a machine it rests
    /// on, the machine whose guarantee discharges it; a machine held to an
    /// assumption by its document alone is no machine the guarantee rests
    /// on. Turns red if the circle between the post and the gate is not
    /// closed, the bell is drawn into it, or a machine that assumes nothing
    /// rests on another.
    #[test]
    fn a_guarantee_rests_on_each_machine_around_its_discharges() {
        let assumptions = assumed();
        assert_eq!(reach(&assumptions, 0), BTreeSet::from([0, 1]));
        assert_eq!(reach(&assumptions, 1), BTreeSet::from([0, 1]));
        assert_eq!(reach(&assumptions, 2), BTreeSet::from([2]));
        assert_eq!(reach(&assumptions[..1], 1), BTreeSet::from([1]));
    }

    /// docs/adr/0214, D14: the run of a discharge of an event that keeps
    /// coming asks whether its guarantee keeps sending one, and where it does
    /// not hold says that a macrostep the guarantee admits brings none; a
    /// guarantee rests on the machine whose guarantee discharges progress as
    /// on any other. Turns red if a discharge of progress is asked or said as
    /// one of a condition each event meets, or one of safety as one of
    /// progress, or the machine that discharges progress is left out of what
    /// a guarantee rests on.
    #[test]
    fn a_discharge_of_progress_is_asked_of_the_event_that_keeps_coming() {
        let mut assumptions = assumed();
        assumptions.push(Discharged {
            req: "GATE-ENV-2".to_string(),
            of: 1,
            senders: vec![sender("bell", 2, Some("BELL-1"))],
            outside: None,
            progress: true,
        });
        assert_eq!(
            implication(&assumptions[2], "BELL-1", "bell", "gate"),
            (
                "whether `BELL-1` of `bell` keeps sending `gate` an event `GATE-ENV-2` says \
                 keeps coming"
                    .to_string(),
                "`BELL-1` admits a macrostep whose sends bring `gate` no event `GATE-ENV-2` \
                 says keeps coming"
                    .to_string(),
            )
        );
        assert_eq!(
            implication(&assumptions[1], "POST-1", "post", "gate"),
            (
                "whether `POST-1` of `post` implies `GATE-ENV-1` of `gate`".to_string(),
                "`POST-1` admits a send of an event `GATE-ENV-1` excludes".to_string(),
            )
        );
        assert_eq!(reach(&assumptions, 1), BTreeSet::from([0, 1, 2]));
        assert_eq!(reach(&assumptions[2..], 1), BTreeSet::from([1, 2]));
        assert_eq!(reach(&assumptions[..2], 1), BTreeSet::from([0, 1]));
    }

    /// docs/adr/0214, D9: a guarantee its machine keeps alone, every
    /// discharge it rests on standing, holds within the bounds each machine
    /// it rests on was judged alone within, each named with its machine and
    /// once, and a line names the discharges and what those machines still
    /// assume. Turns red if a bound of a machine it rests on is dropped, one
    /// of a machine it does not rest on is named, a bound is said with no
    /// machine, or the line leaves out a discharge or an assumption nothing
    /// discharges.
    #[test]
    fn a_guarantee_kept_alone_holds_within_the_bounds_of_what_it_rests_on() {
        let members = yard();
        let discharges = discharged();
        let assumptions = assumed();
        let none: Vec<Vec<String>> = vec![Vec::new(); 3];
        let rests = format!("{POST_DISCHARGED}; {GATE_DISCHARGED}; {BELL_DISCHARGED}");
        for (req, member, keeper) in [("GUARD-1", 0, "post"), ("GUARD-2", 1, "gate")] {
            let guarantee = placed(req, member);
            let reach = reach(&assumptions, member);
            assert_eq!(
                said(&guarantee, &members, &discharges, &none, &reach),
                (
                    Verdict::HoldsWithin {
                        bounds: vec![
                            format!("`post`: {MOST}"),
                            format!("`post`: {DATA}"),
                            format!("`gate`: {MOST}"),
                        ]
                    },
                    Some(format!(
                        "{req}: holds of the deployment at every size of it, by composition: \
                         `{keeper}` keeps it judged alone; {rests}"
                    ))
                )
            );
        }
        // What the gate still assumes is named with what rests on the gate.
        let mut residual = none.clone();
        residual[1] = vec!["GATE-ENV-2".to_string()];
        residual[2] = vec!["BELL-ENV-1".to_string()];
        let guarantee = placed("GUARD-1", 0);
        let (_, line) = said(
            &guarantee,
            &members,
            &discharges,
            &residual,
            &reach(&assumptions, 0),
        );
        assert_eq!(
            line,
            Some(format!(
                "GUARD-1: holds of the deployment at every size of it, by composition: `post` \
                 keeps it judged alone; {rests}; `gate` assumes and nothing discharges GATE-ENV-2"
            ))
        );
        // The bell rests on no one, and was judged of the whole space but
        // for where every macrostep ends.
        let guarantee = placed("GUARD-3", 2);
        assert_eq!(
            said(
                &guarantee,
                &members,
                &discharges,
                &residual,
                &reach(&assumptions, 2)
            ),
            (
                within(&["`bell`: the most events from outside (1)"]),
                Some(
                    "GUARD-3: holds of the deployment at every size of it, by composition: `bell` \
                     keeps it judged alone; `bell` assumes and nothing discharges BELL-ENV-1"
                        .to_string()
                )
            )
        );
        // No bound reached anywhere is the whole space.
        let whole = vec![alone(
            "post",
            &["GUARD-1"],
            Verdict::HoldsOfTheWholeSpace,
            vec![("GUARD-1", Verdict::HoldsOfTheWholeSpace)],
        )];
        let (verdict, _) = said(
            &placed("GUARD-1", 0),
            &whole,
            &[],
            &none[..1],
            &BTreeSet::from([0]),
        );
        assert_eq!(verdict, Verdict::HoldsOfTheWholeSpace);
    }

    /// docs/adr/0214, D9: a guarantee that rests on a discharge that does
    /// not stand is not judged, the discharge named; one its machine breaks
    /// alone is not judged either, since the run may be none of the
    /// deployment's; a vacuous one stays vacuous. Turns red if a guarantee
    /// is said to hold over a discharge that fails, a discharge it does not
    /// rest on stops it, a violation alone is told as one of the
    /// deployment, or a vacuous guarantee is told as holding.
    #[test]
    fn a_guarantee_is_not_judged_where_what_it_rests_on_does_not_stand() {
        let members = yard();
        let assumptions = assumed();
        let none: Vec<Vec<String>> = vec![Vec::new(); 3];
        let mut discharges = discharged();
        discharges[1].fails = Some("`post`: POST-1 (<sce:always>): violated".to_string());
        let fails = "not discharged: `GATE-ENV-1` of `gate` by `POST-1` of `post`: `post`: \
                     POST-1 (<sce:always>): violated";
        for (req, member, keeper) in [("GUARD-1", 0, "post"), ("GUARD-2", 1, "gate")] {
            assert_eq!(
                said(
                    &placed(req, member),
                    &members,
                    &discharges,
                    &none,
                    &reach(&assumptions, member)
                ),
                (
                    Verdict::NotJudged {
                        why: format!(
                            "`{keeper}` keeps it under what it assumes of its peers, and what it \
                             rests on does not stand: {fails}"
                        )
                    },
                    None
                )
            );
        }
        // The bell's guarantee rests on neither.
        let (verdict, line) = said(
            &placed("GUARD-3", 2),
            &members,
            &discharges,
            &none,
            &reach(&assumptions, 2),
        );
        assert!(verdict.holds(), "{verdict}");
        assert!(line.is_some());

        let mut broken = yard();
        broken[0].judgement.verdicts[1].verdict = violated();
        broken[1].judgement.verdicts[1].verdict = Verdict::Vacuous {
            part: "gate.In('closed')".to_string(),
            by: true,
        };
        broken[2].judgement.verdicts.clear();
        let standing = discharged();
        let of = |req: &str, member: usize| {
            said(
                &placed(req, member),
                &broken,
                &standing,
                &none,
                &reach(&assumptions, member),
            )
        };
        assert_eq!(
            of("GUARD-1", 0),
            (
                Verdict::NotJudged {
                    why: format!("`post` {BROKEN_ALONE}")
                },
                None
            )
        );
        assert_eq!(
            of("GUARD-2", 1),
            (
                Verdict::Vacuous {
                    part: "gate.In('closed')".to_string(),
                    by: true
                },
                None
            )
        );
        assert_eq!(
            of("GUARD-3", 2),
            (
                Verdict::NotJudged {
                    why: "`bell` was not judged of it".to_string()
                },
                None
            )
        );
    }

    /// docs/adr/0214, D9: a guarantee discharges an assumption only as its
    /// machine was judged of it, and only where every macrostep of that
    /// machine ends, since a send told in a macrostep that does not end
    /// stands in no observation. A guarantee its bound decides in every fair
    /// run was judged of nothing beyond the bound (docs/adr/0115, D15, the
    /// amendment of 2026-12-20). Turns red if a guarantee that is violated,
    /// was not judged or was not judged within its bound, or one of a machine
    /// with a macrostep that does not end, is taken to discharge.
    #[test]
    fn a_guarantee_discharges_only_as_its_machine_keeps_it() {
        let members = yard();
        assert_eq!(unkept(&members[0], "POST-1"), None);
        assert_eq!(
            unkept(&members[0], "POST-9"),
            Some("`POST-9` was not judged of `post`".to_string())
        );
        let mut broken = yard();
        broken[0].judgement.verdicts[0].verdict = violated();
        assert_eq!(
            unkept(&broken[0], "POST-1"),
            Some("`post`: POST-1 (<sce:always>): violated".to_string())
        );
        let mut decided = yard();
        decided[0].judgement.verdicts[0].verdict = Verdict::DecidedByBound {
            bounds: vec!["the most events from outside (1)".to_string()],
        };
        assert_eq!(
            unkept(&decided[0], "POST-1"),
            Some(format!(
                "`post`: POST-1 (<sce:always>): {}",
                decided[0].judgement.verdicts[0].verdict
            ))
        );
        let mut endless = yard();
        endless[0].judgement.macrosteps = violated();
        assert_eq!(
            unkept(&endless[0], "POST-1"),
            Some(
                "`post`: every macrostep ends: violated, and a send told in a macrostep that \
                 does not end stands in no observation"
                    .to_string()
            )
        );
    }

    /// docs/adr/0214, D9: the judgement fails where a machine's own line
    /// does not hold, a discharge does not stand or a guarantee of the
    /// deployment is violated or not judged, each named; with none of
    /// those, a vacuous property is refused by name; and it passes where
    /// each holds. Turns red if a discharge that fails with no guarantee
    /// resting on it is let through, a guarantee of the deployment is told
    /// twice, as its machine's own line too, or a machine's vacuous
    /// guarantee is told with no machine.
    #[test]
    fn a_judgement_fails_by_each_line_that_does_not_hold() {
        let verdict = |req: &str, verdict: Verdict| PropertyVerdict {
            req: req.to_string(),
            form: "always".to_string(),
            verdict,
            witness: None,
        };
        let holding = Judgement {
            members: yard(),
            discharges: discharged(),
            verdicts: vec![
                verdict("GUARD-1", within(&[MOST])),
                verdict("GUARD-2", within(&[MOST])),
            ],
        };
        assert!(holding.failure("p.scxml").is_none());

        let mut failing = holding.clone();
        failing.members[0].judgement.verdicts[0].verdict = violated();
        // The deployment's guarantee the post was judged of is said once,
        // as the deployment's.
        failing.members[0].judgement.verdicts[1].verdict = violated();
        failing.discharges[1].fails = Some("`post`: POST-1 (<sce:always>): violated".to_string());
        failing.verdicts[0].verdict = Verdict::NotJudged {
            why: "it rests on what does not stand".to_string(),
        };
        match failing.failure("p.scxml") {
            Some(FormalError::Verdict {
                manifest,
                runs,
                failures,
            }) => {
                assert_eq!(manifest, "p.scxml");
                // Each machine's macrosteps and guarantees, and each
                // discharge.
                assert_eq!(runs, 3 + 3 + 2 + 3);
                assert_eq!(
                    failures,
                    [
                        "`post`: POST-1 (<sce:always>): violated",
                        "not discharged: `GATE-ENV-1` of `gate` by `POST-1` of `post`: `post`: \
                         POST-1 (<sce:always>): violated",
                        "GUARD-1 (<sce:always>): not judged: it rests on what does not stand",
                    ]
                );
            }
            other => panic!("expected formal/verdict, got {other:?}"),
        }

        let mut endless = holding.clone();
        endless.members[2].judgement.macrosteps = violated();
        assert!(matches!(
            endless.failure("p.scxml"),
            Some(FormalError::Verdict { failures, .. })
                if failures == ["`bell`: every macrostep ends: violated"]
        ));

        let mut vacuous = holding.clone();
        vacuous.members[1].judgement.verdicts[0].verdict = Verdict::Vacuous {
            part: "sent('#post', 'post.revoke')".to_string(),
            by: true,
        };
        match vacuous.failure("p.scxml") {
            Some(FormalError::PropertyRefused { refusals, .. }) => assert_eq!(
                refusals,
                [
                    "`gate`: `GATE-1` (<sce:always>): vacuous: it holds though `sent('#post', \
                  'post.revoke')` is replaced by true, so it passes for nothing in that part"
                ]
            ),
            other => panic!("expected formal/property-refused, got {other:?}"),
        }
    }

    /// The guarantee of the yard's post and gate together, resting on what
    /// each guarantees alone.
    fn joined() -> Joined {
        Joined {
            req: "GUARD-4".to_string(),
            form: "always",
            members: vec![0, 1],
            premises: vec![(0, "POST-1".to_string()), (1, "GATE-1".to_string())],
            obligation: "Joined1".to_string(),
            strengthened: vec![Strengthened {
                part: "post.In('shut')".to_string(),
                by: true,
                operator: "Joined1Stronger1".to_string(),
                from: None,
            }],
            through: Vec::new(),
        }
    }

    /// docs/adr/0214, D13: a guarantee of several machines rests on the
    /// guarantees of each its statement reads, which must hold as their
    /// machines were judged alone, and on every discharge of an assumption
    /// of those machines. Turns red if a premise that is violated or was
    /// never judged, or a discharge that fails, lets the statement be run.
    #[test]
    fn a_guarantee_of_several_machines_rests_on_what_holds_of_each() {
        let reach = BTreeSet::from([0, 1]);
        assert_eq!(unstood(&joined(), &yard(), &discharged(), &reach), None);

        let mut members = yard();
        members[0].judgement.verdicts[0].verdict = violated();
        assert_eq!(
            unstood(&joined(), &members, &discharged(), &reach),
            Some(
                "it rests on what does not hold: `post`: POST-1 (<sce:always>): violated"
                    .to_string()
            )
        );

        let mut unjudged = joined();
        unjudged.premises[1].1 = "GATE-9".to_string();
        assert_eq!(
            unstood(&unjudged, &yard(), &discharged(), &reach),
            Some("it rests on what does not hold: `GATE-9` was not judged of `gate`".to_string())
        );

        let mut failing = discharged();
        failing[2].fails = Some("`bell` sends `gate` an event the assumption excludes".to_string());
        assert_eq!(
            unstood(&joined(), &yard(), &failing, &reach),
            Some(format!(
                "the machines it reads keep their guarantees under what they assume of their \
                 peers, and what it rests on does not stand: {}",
                failing[2]
            ))
        );
        // A discharge of a machine it does not rest on is not read.
        assert_eq!(
            unstood(&joined(), &yard(), &failing, &BTreeSet::from([0])),
            None
        );
    }

    /// docs/adr/0214, D13: a guarantee of several machines whose statement
    /// holds holds within the bounds of each machine it rests on, each
    /// named with its machine and once, and a line names the guarantees it
    /// rests on and the discharges; one whose statement does not hold is
    /// not judged, and one that still holds with a part made stronger is
    /// vacuous. Turns red if the bound of a premise is dropped, the line
    /// leaves out a guarantee it rests on, or a statement that does not
    /// hold is said to hold.
    #[test]
    fn a_guarantee_of_several_machines_is_said_as_its_statement_answered() {
        let members = yard();
        let discharges = discharged();
        let none: Vec<Vec<String>> = vec![Vec::new(); 3];
        let reach = BTreeSet::from([0, 1]);
        let guarantee = joined();
        assert_eq!(
            together(
                &guarantee,
                &members,
                &discharges,
                &none,
                &reach,
                Answered::Holds(None)
            ),
            (
                Verdict::HoldsWithin {
                    bounds: vec![
                        format!("`post`: {MOST}"),
                        format!("`post`: {DATA}"),
                        format!("`gate`: {MOST}"),
                    ]
                },
                Some(format!(
                    "GUARD-4: holds of the deployment at every size of it, by composition: \
                     `post` keeps POST-1 and `gate` keeps GATE-1 judged alone, which imply it \
                     at every count the wires allow; {POST_DISCHARGED}; {GATE_DISCHARGED}; \
                     {BELL_DISCHARGED}"
                ))
            )
        );
        assert_eq!(
            together(
                &guarantee,
                &members,
                &discharges,
                &none,
                &reach,
                Answered::Unmet
            ),
            (
                Verdict::NotJudged {
                    why: "the guarantees it rests on (`POST-1` of `post`, `GATE-1` of \
                          `gate`) do not imply it at every count the wires allow, which a \
                          guarantee of several machines holds by composition only where they \
                          do: the product judges it at a cutoff (<sce:wire most>)"
                        .to_string()
                },
                None
            )
        );
        assert_eq!(
            together(
                &guarantee,
                &members,
                &discharges,
                &none,
                &reach,
                Answered::Vacuous(&guarantee.strengthened[0])
            ),
            (
                Verdict::Vacuous {
                    part: "post.In('shut')".to_string(),
                    by: true
                },
                None
            )
        );
        assert_eq!(
            together(
                &guarantee,
                &members,
                &discharges,
                &none,
                &reach,
                Answered::Unjudged("the run did not answer".to_string())
            ),
            (
                Verdict::NotJudged {
                    why: "the run did not answer".to_string()
                },
                None
            )
        );
        // Resting on no guarantee, what the wires allow alone implies it.
        let mut bare = joined();
        bare.premises.clear();
        let (_, line) = together(&bare, &members, &[], &none, &reach, Answered::Holds(None));
        assert_eq!(
            line,
            Some(
                "GUARD-4: holds of the deployment at every size of it, by composition: what the \
                 wires allow implies it, with no guarantee of the machines it reads"
                    .to_string()
            )
        );
    }

    /// docs/adr/0214, D19: a step of several machines whose statement does
    /// not hold is said as an `<sce:always>` of several machines is, with
    /// the guarantees it rests on, and not as one of progress, which names
    /// the guarantees of progress it might have rested on. Turns red if a
    /// step is taken for a guarantee of progress.
    #[test]
    fn a_step_of_several_machines_is_said_as_an_always_of_them_is() {
        let step = Joined {
            form: "step",
            ..joined()
        };
        let none: Vec<Vec<String>> = vec![Vec::new(); 3];
        let reach = BTreeSet::from([0, 1]);
        assert_eq!(
            together(
                &step,
                &yard(),
                &discharged(),
                &none,
                &reach,
                Answered::Unmet
            ),
            (
                Verdict::NotJudged {
                    why: "the guarantees it rests on (`POST-1` of `post`, `GATE-1` of `gate`) \
                          do not imply it at every count the wires allow, which a guarantee of \
                          several machines holds by composition only where they do: the product \
                          judges it at a cutoff (<sce:wire most>)"
                        .to_string()
                },
                None
            )
        );
    }

    /// docs/adr/0214, D18: a guarantee of progress of several machines that
    /// holds through a guarantee of progress of one of them holds within the
    /// bounds of that one too, and the line names it among the guarantees it
    /// rests on; one that no guarantee of progress implies is not judged,
    /// each that might have named. Turns red if the guarantee of progress it
    /// rests on is left out of the line or of the bounds, or the reason it is
    /// not judged leaves out what it might have rested on.
    #[test]
    fn a_guarantee_of_progress_of_several_machines_is_said_through_the_one_it_rests_on() {
        let mut members = yard();
        members[2].judgement.verdicts.push(PropertyVerdict {
            req: "BELL-2".to_string(),
            form: "recurs".to_string(),
            verdict: within(&["the most events from outside (1)"]),
            witness: None,
        });
        let discharges = discharged();
        let none: Vec<Vec<String>> = vec![Vec::new(); 3];
        let reach = BTreeSet::from([0, 2]);
        let through = Through {
            member: 2,
            req: "BELL-2".to_string(),
            obligation: "Joined1Through1".to_string(),
        };
        let guarantee = Joined {
            req: "GUARD-5".to_string(),
            form: "recurs",
            members: vec![0, 2],
            premises: vec![(0, "POST-1".to_string())],
            obligation: "Joined1".to_string(),
            strengthened: Vec::new(),
            through: vec![through.clone()],
        };
        assert_eq!(
            together(
                &guarantee,
                &members,
                &discharges,
                &none,
                &reach,
                Answered::Holds(Some(&through))
            ),
            (
                Verdict::HoldsWithin {
                    bounds: vec![
                        format!("`post`: {MOST}"),
                        format!("`post`: {DATA}"),
                        "`bell`: the most events from outside (1)".to_string(),
                    ]
                },
                Some(format!(
                    "GUARD-5: holds of the deployment at every size of it, by composition: \
                     `post` keeps POST-1 and `bell` keeps BELL-2 judged alone, which imply it \
                     at every count the wires allow; {POST_DISCHARGED}"
                ))
            )
        );
        assert_eq!(
            together(
                &guarantee,
                &members,
                &discharges,
                &none,
                &reach,
                Answered::Unmet
            ),
            (
                Verdict::NotJudged {
                    why: "no guarantee of progress of the machines it reads (`BELL-2` of \
                          `bell`) implies it with the guarantees it rests on (`POST-1` of \
                          `post`) at every count the wires allow, which a guarantee of \
                          progress of several machines holds by composition only where one \
                          does: the product judges it at a cutoff (<sce:wire most>)"
                        .to_string()
                },
                None
            )
        );
        assert_eq!(
            not_held_alone(&members[2], "BELL-2"),
            None,
            "the guarantee of progress holds alone"
        );
        assert_eq!(
            not_held_alone(&members[2], "BELL-9"),
            Some("`BELL-9` was not judged of `bell`".to_string())
        );
    }
}
