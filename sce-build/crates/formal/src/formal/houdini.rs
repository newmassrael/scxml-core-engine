// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The largest inductive subset of a model's candidate invariants, found by
//! Houdini (Flanagan and Leino, "Houdini, an Annotation Assistant for
//! ESC/Java", FME 2001; docs/adr/0156, D9).
//!
//! A candidate is a state predicate the model defines. A set of candidates is
//! inductive when every initial state satisfies each of them and every step
//! from a state that satisfies all of them ends in a state that satisfies
//! each; their conjunction then holds of every reachable state, after
//! executions of every length (Lamport, Specifying Systems, 8.9). Houdini
//! starts from every candidate and drops each one a check refutes: first each
//! one an initial state violates, then, round by round, each one a step of
//! some action breaks from a state that satisfies every candidate left at the
//! start of the round, until a round refutes none.
//!
//! What it reaches is the largest inductive subset of the candidates, and it
//! does not depend on the order of the checks. The union of two inductive
//! subsets is inductive, since a state that satisfies every candidate of the
//! union satisfies every candidate of each, so there is one largest. A
//! candidate refuted relative to a set S is in no inductive subset of S,
//! since the state that refutes it satisfies every candidate of any subset of
//! S too; so a round drops no candidate of the largest inductive subset of
//! what it starts from, and a round that drops none leaves a set that is
//! inductive, which is therefore that largest one: the greatest fixed point
//! of the step that drops what is refuted.
//!
//! A step is checked one action at a time, one obligation per action of
//! `Next` (docs/adr/0156, "Amended: D4 as built", item 1), and the set
//! reached is checked once more against `Next` itself, so an action list
//! that is not `Next`'s is found where it would change the answer. A check
//! asks first whether every candidate it checks holds together, and only
//! where they do not, each alone: a state violates a conjunction exactly
//! when it violates one of its conjuncts, so the answer is the same. Each
//! action of a round is asked of the whole set the round starts from, so no
//! check of a round waits on another: they are made at once, as many as the
//! judge's `--jobs` allows ([`Budget`]), and what is reached, and what
//! dropped each candidate, is the same however they are scheduled
//! ([`fixed_point`]).
//!
//! The checker is Apalache ([`ApalacheChecker`]), which decides an
//! obligation symbolically over every state the predicate it starts from
//! allows, at the parameters of the configuration the entry names, as the
//! step of an inductive run is decided ([`super::inductive`]). The manifest
//! records the subset the judge reaches, and a recorded subset that is no
//! longer the fixed point is refused. A property among the candidates holds
//! for every length at that size where it is in the subset, and is not
//! judged, with the counterexample to induction that dropped it, where it is
//! not. As a check that cannot fail shows nothing (docs/adr/0115, D5), each
//! entry names a run with one candidate of its subset taken out, which must
//! take another with it: the candidate is needed.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::apalache;
use super::inductive::is_name;
use super::kept_runs::{self, KeptRuns};
use super::models::{self, Manifest, Model, Records};
use super::progress;
use super::theorems::{Action, Library};
use super::tla_lex;
use super::tlaps::Jobs;
use super::tlc;
use super::FormalError;

const HOUDINI_KEYS: &[&str] = &[
    "module",
    "config",
    "types",
    "gen",
    "actions",
    "candidates",
    "properties",
    "subset",
    "needed",
];
const NEEDED_KEYS: &[&str] = &["without", "subset"];

/// The operator of the module the judge writes that a step starts from: each
/// variable any value of its type where the entry gives a bound (`gen`), the
/// types where it names them, and every candidate assumed.
pub const START: &str = "HoudiniStart";

/// The standard module of Apalache's whose `Gen` gives a variable any value
/// of its type: the module the judge writes extends it where the entry gives
/// a bound, so the model it judges need not, and a theorem may read the
/// model (docs/adr/0179, "Amended 2026-12-06: the proof side reads core
/// TLA+").
const GEN_MODULE: &str = "Apalache";

/// The operator of that module that is the candidates one check asks of.
pub const CHECKED: &str = "HoudiniChecked";

/// What the name of the operator of one action's step adds before the
/// action's name.
pub const STEP_PREFIX: &str = "HoudiniStep";

/// What the name of the module the judge writes beside a model adds to the
/// model's name.
pub const MODULE_SUFFIX: &str = "Houdini";

/// One Houdini entry of a model, as `schemas/sce-formal-models.v1.schema.json`
/// describes it: the candidates of a module, the actions of its `Next`, the
/// configuration whose constants fix the size, and what the judge recorded.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Houdini {
    /// The module the candidates are definitions of: the model's module, or
    /// one it reads (a document's flat module), where it is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    /// The configuration whose CONSTANTS fix the parameters.
    pub config: String,
    /// An operator of the module that types the variables, conjoined with
    /// the candidates assumed where a step starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub types: Option<String>,
    /// The longest a sequence or a set of a variable may be in the state a
    /// step starts from: the module the judge writes gives every variable of
    /// the module any value of its type within this bound, by Apalache's
    /// `Gen`, conjoined with the types and the candidates assumed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gen: Option<u64>,
    /// The actions whose disjunction `Next` is, in its order, with the sets
    /// `Next` quantifies their parameters over.
    #[serde(default)]
    pub actions: Vec<Action>,
    /// The candidates, each an operator of no argument, in the order the
    /// subset is written in.
    #[serde(default)]
    pub candidates: Vec<String>,
    /// The candidates a holding run of the model checks, each reported as
    /// holding for every length at the size named, or as not judged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<String>,
    /// The largest inductive subset of the candidates, as the judge recorded
    /// it; none is no record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subset: Option<Vec<String>>,
    /// The runs with one candidate of the subset taken out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needed: Vec<Needed>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// A run of an entry with one candidate taken out: the largest inductive
/// subset of the others, which must lack another candidate of the entry's
/// subset, so the one taken out is needed by it.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Needed {
    pub without: String,
    /// The subset the judge recorded of the run; none is no record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subset: Option<Vec<String>>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl Houdini {
    /// The module the candidates are of: the one the entry names, else the
    /// model's.
    pub fn module_of<'a>(&'a self, model: &'a Model) -> &'a str {
        self.module.as_deref().unwrap_or(&model.module)
    }

    /// The candidates but `without`, in their order.
    pub fn candidates_without(&self, without: &str) -> Vec<String> {
        self.candidates
            .iter()
            .filter(|candidate| candidate.as_str() != without)
            .cloned()
            .collect()
    }

    /// What a shard plan weighs a judgement of the entry: one per obligation
    /// of a round of every candidate, for the entry and for each run without
    /// a candidate. Its time is the solver's, as an inductive run's is.
    pub fn weight(&self) -> u64 {
        let round = self.candidates.len() * (self.actions.len() + 1);
        let runs = 1 + self.needed.len();
        u64::try_from(round * runs).unwrap_or(u64::MAX).max(1)
    }
}

/// The name a report and a shard plan give the Houdini entry of `module` at
/// `config`.
pub fn unit_name(module: &str, config: &str) -> String {
    format!("{config} [Houdini of {module}]")
}

/// The operator of the module the judge writes that is one step of `action`.
pub fn step_operator(action: &str) -> String {
    format!("{STEP_PREFIX}{action}")
}

/// What a checker is asked of the candidates it checks.
#[derive(Debug, Clone, Copy)]
pub enum Obligation<'a> {
    /// Every initial state satisfies each.
    Base,
    /// Every step of `action` from a state that satisfies the types and
    /// every candidate of `assumed` ends in a state that satisfies each.
    Step {
        action: &'a Action,
        assumed: &'a [String],
    },
    /// The same of a step of `Next` itself.
    Next { assumed: &'a [String] },
}

impl Obligation<'_> {
    /// The obligation, as a report names it.
    pub fn name(self) -> String {
        match self {
            Obligation::Base => "the base".to_string(),
            Obligation::Step { action, .. } => format!("a step of {}", action.name),
            Obligation::Next { .. } => "a step of Next".to_string(),
        }
    }
}

/// What a checker answered of one obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Every candidate checked holds of every state the obligation reaches.
    Holds,
    /// A state the obligation reaches violates a candidate checked: what the
    /// checker printed of it, for a step a counterexample to induction.
    Refuted(String),
    /// The checker judged nothing: why, and what it printed.
    Undecided { why: String, output: String },
}

/// What decides an obligation of Houdini. The checks of a round are made at
/// once, each on a thread of its own, so one checker is shared among them.
pub trait Checker: Sync {
    /// Whether every candidate of `checked` holds of every state
    /// `obligation` reaches.
    fn check(&self, obligation: Obligation<'_>, checked: &[String]) -> Result<Answer, FormalError>;
}

/// The megabytes `auto` sets aside for each run of Apalache a round of
/// Houdini makes at once.
pub const AUTO_MB_PER_RUN: u64 = 4096;

/// The checks a round of Houdini makes at once, and the memory each run of
/// Apalache is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub jobs: NonZeroUsize,
    pub memory: tlc::Memory,
}

impl Budget {
    /// The budget of `jobs` within what the judge was `given`: `auto` makes
    /// as many checks at once as it was given processors and
    /// [`AUTO_MB_PER_RUN`] of memory for, at least one; the memory is divided
    /// among them ([`tlc::Memory::divided`]).
    pub fn within(jobs: Jobs, given: tlc::Resources) -> Self {
        let jobs = match jobs {
            Jobs::Count(count) => count,
            Jobs::Auto => {
                let by_memory = usize::try_from(given.memory.total_mb() / AUTO_MB_PER_RUN)
                    .unwrap_or(usize::MAX);
                NonZeroUsize::new(given.workers.get().min(by_memory)).unwrap_or(NonZeroUsize::MIN)
            }
        };
        Self {
            jobs,
            memory: given.memory.divided(jobs),
        }
    }
}

/// A candidate dropped, and what dropped it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refutation {
    pub candidate: String,
    /// The round it was dropped in: 0 for the base, then each round of steps
    /// from 1.
    pub round: usize,
    /// The obligation that refuted it ([`Obligation::name`]).
    pub obligation: String,
    /// What the checker printed of the state that refutes it.
    pub counterexample: String,
}

/// Where Houdini ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixedPoint {
    /// The largest inductive subset, in the candidates' order; each
    /// candidate refuted, in the order dropped; and the rounds of steps, the
    /// last of which refuted none.
    Reached {
        subset: Vec<String>,
        refuted: Vec<Refutation>,
        rounds: usize,
    },
    /// An obligation the checker judged nothing of, or answered as no checker
    /// of one formula answers, or the subset reached broken by a step of
    /// `Next` no action declared takes: why, and what the checker printed.
    Unjudged {
        obligation: String,
        why: String,
        output: String,
    },
}

impl FixedPoint {
    /// The subset reached, where one was.
    pub fn subset(&self) -> Option<&[String]> {
        match self {
            FixedPoint::Reached { subset, .. } => Some(subset),
            FixedPoint::Unjudged { .. } => None,
        }
    }
}

/// What one obligation refuted of the candidates it checked: each candidate,
/// with what the checker printed of the state that refutes it.
type Refuted = Vec<(String, String)>;

/// The first check, in the order asked, that judged nothing: its place among
/// the checks, why, and what the checker printed.
struct Undecided {
    at: usize,
    why: String,
    output: String,
}

/// What `checker` answers of each check of `asked` (an obligation and the
/// candidates it checks), at most `jobs` made at once: for each, none where
/// every candidate checked holds, else what the checker printed of the state
/// that refutes one. The checks are begun in the order asked and their
/// answers read in that order, whatever order they end in, so the first that
/// judged nothing, or failed, is the one returned however they were
/// scheduled. None is begun after one that judged nothing: every check before
/// that one was begun before it, so it is still the first. A check is made in
/// the steps of the judgement that asked for it ([`progress::steps_here`]).
fn decided(
    checker: &dyn Checker,
    jobs: NonZeroUsize,
    asked: &[(Obligation<'_>, &[String])],
) -> Result<Result<Vec<Option<String>>, Undecided>, FormalError> {
    let next = AtomicUsize::new(0);
    let stop = AtomicUsize::new(usize::MAX);
    let answers: Mutex<BTreeMap<usize, Result<Answer, FormalError>>> = Mutex::new(BTreeMap::new());
    let steps = progress::steps_here();
    std::thread::scope(|scope| {
        for _ in 0..jobs.get().min(asked.len()) {
            crate::stack::spawn_scoped(scope, || {
                let _steps: Vec<progress::Step> =
                    steps.iter().cloned().map(progress::step).collect();
                loop {
                    let at = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(obligation, checked)) = asked.get(at) else {
                        break;
                    };
                    if at > stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let answer = checker.check(obligation, checked);
                    if !matches!(answer, Ok(Answer::Holds | Answer::Refuted(_))) {
                        stop.fetch_min(at, Ordering::SeqCst);
                    }
                    answers
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(at, answer);
                }
            });
        }
    });
    let mut broken = Vec::with_capacity(asked.len());
    for (at, answer) in answers.into_inner().unwrap_or_else(PoisonError::into_inner) {
        match answer? {
            Answer::Holds => broken.push(None),
            Answer::Refuted(output) => broken.push(Some(output)),
            Answer::Undecided { why, output } => return Ok(Err(Undecided { at, why, output })),
        }
    }
    Ok(Ok(broken))
}

/// The fixed point left unjudged at `obligation`: why, and what the checker
/// printed.
fn unjudged(obligation: Obligation<'_>, why: String, output: String) -> FixedPoint {
    FixedPoint::Unjudged {
        obligation: obligation.name(),
        why,
        output,
    }
}

/// What each of `obligations` refutes of `checked`: all of them asked
/// together, and each alone only where they do not hold together, since a
/// state violates a conjunction exactly when it violates one of its
/// conjuncts. The checks together of every obligation are made at once, then
/// the checks alone. The first of them, in that order, that judged nothing,
/// or an obligation refuted together and by no candidate alone, leaves the
/// fixed point unjudged.
fn refuted_by_each(
    checker: &dyn Checker,
    jobs: NonZeroUsize,
    obligations: &[Obligation<'_>],
    checked: &[String],
) -> Result<Result<Vec<Refuted>, FixedPoint>, FormalError> {
    let mut refuted: Vec<Refuted> = vec![Vec::new(); obligations.len()];
    if checked.is_empty() {
        return Ok(Ok(refuted));
    }
    let together: Vec<(Obligation<'_>, &[String])> = obligations
        .iter()
        .map(|&obligation| (obligation, checked))
        .collect();
    let broken = match decided(checker, jobs, &together)? {
        Ok(broken) => broken,
        Err(Undecided { at, why, output }) => {
            return Ok(Err(unjudged(obligations[at], why, output)))
        }
    };
    let mut alone: Vec<(usize, &String)> = Vec::new();
    for (at, output) in broken.iter().enumerate() {
        match (output, checked) {
            (None, _) => {}
            (Some(output), [only]) => refuted[at].push((only.clone(), output.clone())),
            (Some(_), _) => alone.extend(checked.iter().map(|candidate| (at, candidate))),
        }
    }
    let asked: Vec<(Obligation<'_>, &[String])> = alone
        .iter()
        .map(|&(at, candidate)| (obligations[at], std::slice::from_ref(candidate)))
        .collect();
    let each = match decided(checker, jobs, &asked)? {
        Ok(each) => each,
        Err(Undecided { at, why, output }) => {
            return Ok(Err(unjudged(obligations[alone[at].0], why, output)))
        }
    };
    for (&(at, candidate), output) in alone.iter().zip(each) {
        if let Some(output) = output {
            refuted[at].push((candidate.clone(), output));
        }
    }
    for (at, output) in broken.into_iter().enumerate() {
        if let (Some(together), true) = (output, refuted[at].is_empty()) {
            return Ok(Err(unjudged(
                obligations[at],
                "the checker refuted the candidates together and none of them alone, which no \
                 checker of one formula answers"
                    .to_string(),
                together,
            )));
        }
    }
    Ok(Ok(refuted))
}

/// The largest inductive subset of `candidates` for a `Next` that is the
/// disjunction of `actions`, as `checker` decides each obligation, at most
/// `jobs` checks at once: Houdini's greatest fixed point, or the obligation
/// it could not decide.
///
/// Every action of a round is asked of the whole set the round starts from,
/// so no check of a round waits on another, and they are made at once. What
/// a round drops is what any action refutes, which no order of the checks
/// moves, and a candidate more than one action refutes is dropped by the
/// first of them in the actions' order. So the subset, the rounds and what
/// dropped each candidate are the same at any number of checks at once.
pub fn fixed_point(
    candidates: &[String],
    actions: &[Action],
    checker: &dyn Checker,
    jobs: NonZeroUsize,
) -> Result<FixedPoint, FormalError> {
    let mut subset = candidates.to_vec();
    let mut refuted: Vec<Refutation> = Vec::new();
    let base: Refuted = match refuted_by_each(checker, jobs, &[Obligation::Base], &subset)? {
        Ok(each) => each.into_iter().flatten().collect(),
        Err(unjudged) => return Ok(unjudged),
    };
    subset.retain(|candidate| !base.iter().any(|(out, _)| out == candidate));
    refuted.extend(
        base.into_iter()
            .map(|(candidate, counterexample)| Refutation {
                candidate,
                round: 0,
                obligation: Obligation::Base.name(),
                counterexample,
            }),
    );
    let mut rounds = 0;
    loop {
        rounds += 1;
        let assumed = subset.clone();
        let obligations: Vec<Obligation<'_>> = actions
            .iter()
            .map(|action| Obligation::Step {
                action,
                assumed: &assumed,
            })
            .collect();
        let each = match refuted_by_each(checker, jobs, &obligations, &assumed)? {
            Ok(each) => each,
            Err(unjudged) => return Ok(unjudged),
        };
        let mut found: Vec<Refutation> = Vec::new();
        for (obligation, by) in obligations.iter().zip(each) {
            for (candidate, counterexample) in by {
                if !found.iter().any(|out| out.candidate == candidate) {
                    found.push(Refutation {
                        candidate,
                        round: rounds,
                        obligation: obligation.name(),
                        counterexample,
                    });
                }
            }
        }
        if found.is_empty() {
            break;
        }
        subset.retain(|candidate| !found.iter().any(|out| &out.candidate == candidate));
        for candidate in &assumed {
            if let Some(at) = found.iter().position(|out| &out.candidate == candidate) {
                refuted.push(found.swap_remove(at));
            }
        }
    }
    if !subset.is_empty() {
        let obligation = Obligation::Next { assumed: &subset };
        match checker.check(obligation, &subset)? {
            Answer::Holds => {}
            Answer::Refuted(output) => {
                return Ok(FixedPoint::Unjudged {
                    obligation: obligation.name(),
                    why: "a step of Next breaks the subset every action declared keeps, so the \
                          actions declared are not Next's"
                        .to_string(),
                    output,
                })
            }
            Answer::Undecided { why, output } => {
                return Ok(FixedPoint::Unjudged {
                    obligation: obligation.name(),
                    why,
                    output,
                })
            }
        }
    }
    Ok(FixedPoint::Reached {
        subset,
        refuted,
        rounds,
    })
}

/// What the runs of one entry found: the fixed point of every candidate, and
/// of every candidate but the one each run without one takes out, in the
/// order the entry names those runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub whole: FixedPoint,
    pub needed: Vec<FixedPoint>,
}

/// Run Houdini for `entry` and for each of its runs without a candidate, at
/// most `jobs` checks at once.
pub fn run(
    entry: &Houdini,
    checker: &dyn Checker,
    jobs: NonZeroUsize,
) -> Result<Found, FormalError> {
    let whole = fixed_point(&entry.candidates, &entry.actions, checker, jobs)?;
    let mut needed = Vec::with_capacity(entry.needed.len());
    for run in &entry.needed {
        let rest = entry.candidates_without(&run.without);
        needed.push(fixed_point(&rest, &entry.actions, checker, jobs)?);
    }
    Ok(Found { whole, needed })
}

/// `names` as a report lists them, in their order.
fn shown(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("'{name}'")).collect();
    format!("[{}]", quoted.join(", "))
}

/// How `reached` differs from `recorded`.
fn difference(recorded: &[String], reached: &[String]) -> String {
    let recorded_set: BTreeSet<String> = recorded.iter().cloned().collect();
    let reached_set: BTreeSet<String> = reached.iter().cloned().collect();
    let lost: BTreeSet<String> = recorded_set.difference(&reached_set).cloned().collect();
    let gained: BTreeSet<String> = reached_set.difference(&recorded_set).cloned().collect();
    let mut parts = Vec::new();
    if !lost.is_empty() {
        parts.push(format!("{} recorded and refuted", models::listed(&lost)));
    }
    if !gained.is_empty() {
        parts.push(format!(
            "{} inductive and not recorded",
            models::listed(&gained)
        ));
    }
    if parts.is_empty() {
        parts.push(format!("recorded in another order than {}", shown(reached)));
    }
    parts.join(", ")
}

/// What is wrong with what `found` says of `entry`, each as one line: an
/// obligation judged nothing of, a recorded subset that is not the fixed
/// point the judge reached (unless `recording`, which writes it), and a run
/// without a candidate that takes no other with it.
pub fn judged(entry: &Houdini, found: &Found, recording: bool) -> Vec<String> {
    let mut wrong = Vec::new();
    let whole = match &found.whole {
        FixedPoint::Unjudged {
            obligation, why, ..
        } => {
            wrong.push(format!("{obligation}: {why}"));
            None
        }
        FixedPoint::Reached { subset, .. } => Some(subset),
    };
    if let (Some(subset), false) = (whole, recording) {
        match &entry.subset {
            None => wrong.push(format!(
                "records no subset, and the fixed point is {}",
                shown(subset)
            )),
            Some(recorded) if recorded != subset => wrong.push(format!(
                "the subset recorded is no longer the fixed point: {}",
                difference(recorded, subset)
            )),
            Some(_) => {}
        }
    }
    for (run, point) in entry.needed.iter().zip(&found.needed) {
        let without = &run.without;
        let rest = match point {
            FixedPoint::Unjudged {
                obligation, why, ..
            } => {
                wrong.push(format!("without {without}: {obligation}: {why}"));
                continue;
            }
            FixedPoint::Reached { subset, .. } => subset,
        };
        if !recording {
            match &run.subset {
                None => wrong.push(format!(
                    "without {without}: records no subset, and the fixed point is {}",
                    shown(rest)
                )),
                Some(recorded) if recorded != rest => wrong.push(format!(
                    "without {without}: the subset recorded is no longer the fixed point: {}",
                    difference(recorded, rest)
                )),
                Some(_) => {}
            }
        }
        let Some(subset) = whole else {
            continue;
        };
        if !subset.contains(without) {
            wrong.push(format!(
                "without {without}: {without} is not in the fixed point, so a run without it \
                 shows nothing needed"
            ));
            continue;
        }
        let others: BTreeSet<&String> = subset.iter().filter(|c| *c != without).collect();
        let kept: BTreeSet<&String> = rest.iter().collect();
        if kept == others {
            wrong.push(format!(
                "without {without}: every other candidate of the subset stays inductive, so \
                 {without} is needed by none"
            ));
        }
    }
    wrong
}

/// The line a report gives an entry whose runs are as declared.
pub fn summary(entry: &Houdini, found: &Found) -> String {
    let FixedPoint::Reached { subset, rounds, .. } = &found.whole else {
        return "judged nothing".to_string();
    };
    let mut said = format!(
        "{} of {} candidate(s) inductive at {}, the fixed point in {rounds} round(s)",
        subset.len(),
        entry.candidates.len(),
        entry.config
    );
    for (run, point) in entry.needed.iter().zip(&found.needed) {
        if let Some(rest) = point.subset() {
            said.push_str(&format!(
                "; without {}, {} of the rest",
                run.without,
                rest.len()
            ));
        }
    }
    said
}

/// What a report says of each property of `entry`, one line each: that it
/// holds for every length at the size its configuration names, where it is in
/// the subset reached, or that it is not judged, with what the checker
/// printed of the counterexample to induction that dropped it, where it is
/// not.
pub fn properties_told(entry: &Houdini, found: &Found) -> Vec<(String, Option<String>)> {
    let FixedPoint::Reached {
        subset, refuted, ..
    } = &found.whole
    else {
        return Vec::new();
    };
    entry
        .properties
        .iter()
        .map(|property| {
            if subset.contains(property) {
                return (
                    format!("     {property} holds for every length at {}", entry.config),
                    None,
                );
            }
            match refuted.iter().find(|out| &out.candidate == property) {
                Some(out) => (
                    format!(
                        "     {property} is not judged: refuted by {} in round {}",
                        out.obligation, out.round
                    ),
                    Some(out.counterexample.clone()),
                ),
                None => (format!("     {property} is not judged"), None),
            }
        })
        .collect()
}

/// What the checker printed of the first obligation of `found` it judged
/// nothing of, where there is one.
pub fn unjudged_output(found: &Found) -> Option<&str> {
    std::iter::once(&found.whole)
        .chain(&found.needed)
        .find_map(|point| match point {
            FixedPoint::Unjudged { output, .. } => Some(output.as_str()),
            FixedPoint::Reached { .. } => None,
        })
}

/// Each name of `listed` that is no candidate of `candidates`, and whether
/// the rest are each a candidate once, in the candidates' order, as one line
/// each, `what` naming the list.
fn listed_problems(what: &str, listed: &[String], candidates: &[String]) -> Vec<String> {
    let mut problems: Vec<String> = listed
        .iter()
        .filter(|name| !candidates.contains(name))
        .map(|name| format!("{what} names {name}, which is no candidate"))
        .collect();
    let wanted: BTreeSet<&String> = listed.iter().collect();
    let ordered: Vec<&String> = candidates
        .iter()
        .filter(|candidate| wanted.contains(candidate))
        .collect();
    if problems.is_empty() && !ordered.iter().copied().eq(listed.iter()) {
        problems.push(format!(
            "{what} lists its candidates otherwise than once each, in the candidates' order"
        ));
    }
    problems
}

/// The names of `names` that are listed twice.
fn twice<'a>(names: impl Iterator<Item = &'a str> + Clone) -> BTreeSet<String> {
    names
        .clone()
        .filter(|name| names.clone().filter(|other| other == name).count() > 1)
        .map(str::to_string)
        .collect()
}

/// What is wrong with the Houdini entries of `manifest`, each as one line,
/// the subsets they record held to as `records` says.
pub fn declared(manifest: &Manifest, formal: &Path, records: Records) -> Vec<String> {
    if manifest.models.iter().all(|model| model.houdini.is_empty()) {
        return Vec::new();
    }
    let library = Library::of(formal);
    manifest
        .models
        .iter()
        .flat_map(|model| declared_one(model, formal, &library, records))
        .collect()
}

/// The configurations the Houdini entries of `model` name, declared by being
/// named.
pub fn configs(model: &Model) -> impl Iterator<Item = &str> {
    model.houdini.iter().map(|entry| entry.config.as_str())
}

/// What is wrong with the Houdini entries `model` declares, each as one
/// line, the modules beside the manifest read into `library`. A subset an
/// entry records, or does not, is judged only where `records` reads it: a
/// judgement that writes it writes the fixed point it reaches.
fn declared_one(model: &Model, formal: &Path, library: &Library, records: Records) -> Vec<String> {
    let mut problems = Vec::new();
    let checked = models::checked_by_holding_runs(model, formal);
    let mut units = BTreeSet::new();
    for entry in &model.houdini {
        let module = entry.module_of(model);
        let unit = unit_name(module, &entry.config);
        let fresh = units.insert(unit.clone());
        let mut say =
            |problem: String| problems.push(format!("{}: {unit}: {problem}", model.module));
        if !fresh {
            say("declared twice".to_string());
        }
        let unknown = models::unknown_keys(&entry.other, HOUDINI_KEYS);
        if !unknown.is_empty() {
            say(format!(
                "unknown keys {}",
                models::listed(&unknown.into_iter().collect())
            ));
        }
        for run in &entry.needed {
            let stray = models::unknown_keys(&run.other, NEEDED_KEYS);
            if !stray.is_empty() {
                say(format!(
                    "the run without {}: unknown keys {}",
                    run.without,
                    models::listed(&stray.into_iter().collect())
                ));
            }
        }
        let mut names: Vec<(&str, &str)> = Vec::new();
        if let Some(named) = &entry.module {
            names.push(("the module", named.as_str()));
        }
        if let Some(types) = &entry.types {
            names.push(("the types", types.as_str()));
        }
        names.extend(entry.candidates.iter().map(|c| ("a candidate", c.as_str())));
        names.extend(entry.properties.iter().map(|p| ("a property", p.as_str())));
        names.extend(entry.actions.iter().map(|a| ("an action", a.name.as_str())));
        for action in &entry.actions {
            names.extend(
                action
                    .params
                    .iter()
                    .map(|p| ("a parameter", p.name.as_str())),
            );
        }
        names.extend(
            entry
                .needed
                .iter()
                .map(|run| ("a candidate taken out", run.without.as_str())),
        );
        for (what, name) in names {
            if !is_name(name) {
                say(format!("{what} {name:?} is no name of an operator"));
            }
        }
        if entry.candidates.is_empty() {
            say("names no candidate".to_string());
        }
        if entry.actions.is_empty() {
            say("declares no action of Next".to_string());
        }
        for (what, repeated) in [
            (
                "candidates",
                twice(entry.candidates.iter().map(String::as_str)),
            ),
            (
                "actions",
                twice(entry.actions.iter().map(|a| a.name.as_str())),
            ),
            (
                "runs without a candidate",
                twice(entry.needed.iter().map(|run| run.without.as_str())),
            ),
        ] {
            if !repeated.is_empty() {
                say(format!("names {what} twice: {}", models::listed(&repeated)));
            }
        }
        if entry.gen == Some(0) {
            say(
                "gives gen 0, which gives no sequence or set of a variable an element: a step \
                 would start from fewer states than the types allow"
                    .to_string(),
            );
        }
        if let Some(types) = &entry.types {
            if entry.candidates.contains(types) {
                say(format!(
                    "{types} gives every variable its type and is a candidate: the types are \
                     assumed of every state a step starts from, and are never dropped"
                ));
            }
        }
        for property in &entry.properties {
            if !entry.candidates.contains(property) {
                say(format!(
                    "the property {property} is no candidate: a property is judged for every \
                     length by staying in the subset (docs/adr/0156, D9)"
                ));
            }
            if !checked.contains(property) {
                say(format!(
                    "the property {property} is checked by no holding run of {}",
                    model.module
                ));
            }
        }
        let path = formal.join(&entry.config);
        if path.is_file() {
            let off = models::parts_taken_out(model, &models::read(&path));
            if !off.is_empty() {
                say(format!(
                    "is judged with {} taken out, and a subset is of the whole protocol",
                    models::listed(&off)
                ));
            }
        } else {
            say("declared, and no such file".to_string());
        }
        let read = records == Records::Read;
        if read {
            match &entry.subset {
                None => say(
                    "records no subset: `formal models --record` writes the fixed point the \
                     judge reaches"
                        .to_string(),
                ),
                Some(subset) => {
                    for problem in listed_problems("its subset", subset, &entry.candidates) {
                        say(problem);
                    }
                }
            }
        }
        if entry.needed.is_empty() {
            say(
                "names no run with a candidate of its subset taken out: a subset no candidate \
                 of which another needs shows nothing Houdini decides (docs/adr/0115, D5)"
                    .to_string(),
            );
        }
        for run in &entry.needed {
            let without = &run.without;
            let what = format!("the run without {without}");
            if !entry.candidates.contains(without) {
                say(format!("{what}: {without} is no candidate"));
            } else if read
                && entry
                    .subset
                    .as_ref()
                    .is_some_and(|subset| !subset.contains(without))
            {
                say(format!(
                    "{what}: {without} is not in the subset, so taking it out shows nothing \
                     needed"
                ));
            }
            if !read {
                continue;
            }
            let Some(rest) = &run.subset else {
                say(format!(
                    "{what}: records no subset: `formal models --record` writes the fixed \
                     point the judge reaches"
                ));
                continue;
            };
            for problem in listed_problems(&format!("{what}: its subset"), rest, &entry.candidates)
            {
                say(problem);
            }
            if let Some(subset) = &entry.subset {
                let others: BTreeSet<&String> = subset.iter().filter(|c| *c != without).collect();
                let kept: BTreeSet<&String> = rest.iter().collect();
                if !kept.is_subset(&others) {
                    say(format!(
                        "{what}: records {}, which the subset without {without} does not hold",
                        shown(rest)
                    ));
                } else if kept == others {
                    say(format!(
                        "{what}: records every other candidate of the subset, so {without} is \
                         needed by none"
                    ));
                }
            }
        }
        if !library.beside.contains(module) {
            say(format!("no {module}.tla beside the manifest"));
            continue;
        }
        if !tla_lex::closure(&model.module, &library.read)
            .iter()
            .any(|read| read == module)
        {
            say(format!("{module} is no module {} reads", model.module));
        }
        let context = library.reads(&[module.to_string()]);
        let mut definitions: Vec<(&str, &str, usize)> = vec![
            ("the initial predicate", "Init", 0),
            ("the next-state relation", "Next", 0),
        ];
        if let Some(types) = &entry.types {
            definitions.push(("the types", types.as_str(), 0));
        }
        definitions.extend(
            entry
                .candidates
                .iter()
                .map(|c| ("the candidate", c.as_str(), 0)),
        );
        definitions.extend(
            entry
                .actions
                .iter()
                .map(|a| ("the action", a.name.as_str(), a.params.len())),
        );
        for (what, name, arity) in definitions {
            match library.definition(&context, name) {
                None => say(format!(
                    "{what} {name} is defined by no module {module} reads"
                )),
                Some(defined) if defined.arity != arity => say(format!(
                    "{what} {name} is given {arity} argument(s), and is defined with {} \
                     (line {})",
                    defined.arity, defined.line
                )),
                Some(_) => {}
            }
        }
        let written = format!("{module}{MODULE_SUFFIX}");
        if library.read.contains_key(&written) {
            say(format!(
                "the judge writes the module {written}, and a module of that name is beside \
                 the manifest or is the judge's"
            ));
        }
        let mut operators = vec![START.to_string(), CHECKED.to_string()];
        operators.extend(entry.actions.iter().map(|a| step_operator(&a.name)));
        for operator in operators {
            if library.definition(&context, &operator).is_some() {
                say(format!(
                    "the judge writes the operator {operator}, which a module {module} reads \
                     defines"
                ));
            }
        }
    }
    problems
}

/// `parts` as the body of a definition: `TRUE` for none, the one alone, or a
/// list of conjuncts.
fn conjunction(parts: &[String]) -> String {
    match parts {
        [] => " TRUE".to_string(),
        [one] => format!(" {one}"),
        _ => parts
            .iter()
            .map(|part| format!("\n    /\\ {part}"))
            .collect(),
    }
}

/// What a step of Houdini starts from before the candidates assumed, as an
/// entry declares it: every variable of the module any value of its type
/// within the entry's bound (`gen`), and the types the entry names.
#[derive(Debug, Clone, Copy)]
pub struct Start<'a> {
    pub gen: Option<u64>,
    /// The variables of the module, those of what it extends first
    /// (`Library::variables_of`).
    pub variables: &'a [String],
    pub types: Option<&'a str>,
}

impl<'a> Start<'a> {
    /// What `entry` declares a step starts from, of the module whose
    /// variables are `variables`.
    pub fn of(entry: &'a Houdini, variables: &'a [String]) -> Self {
        Self {
            gen: entry.gen,
            variables,
            types: entry.types.as_deref(),
        }
    }
}

/// The module the judge writes beside `module` for one check, as its name and
/// its text: `module` extended with the state a step starts from (`start`,
/// then every candidate of `assumed`), the candidates `checked`, and one
/// operator per action, its step with its parameters quantified as `Next`
/// quantifies them. Where `start` gives a bound, the module extends
/// Apalache's module for its `Gen` besides.
pub fn staged_module(
    module: &str,
    start: Start<'_>,
    actions: &[Action],
    assumed: &[String],
    checked: &[String],
) -> (String, String) {
    let name = format!("{module}{MODULE_SUFFIX}");
    let generated: Vec<String> = start
        .gen
        .map(|bound| {
            start
                .variables
                .iter()
                .map(|variable| format!("{variable} = Gen({bound})"))
                .collect()
        })
        .unwrap_or_default();
    let starts: Vec<String> = generated
        .into_iter()
        .chain(start.types.map(str::to_string))
        .chain(assumed.iter().cloned())
        .collect();
    let extended = if start.gen.is_some() {
        format!("{module}, {GEN_MODULE}")
    } else {
        module.to_string()
    };
    let mut text = format!(
        "---- MODULE {name} ----\nEXTENDS {extended}\n{START} =={}\n{CHECKED} =={}\n",
        conjunction(&starts),
        conjunction(checked)
    );
    for action in actions {
        let arguments: Vec<&str> = action.params.iter().map(|p| p.name.as_str()).collect();
        let mut step = if arguments.is_empty() {
            action.name.clone()
        } else {
            format!("{}({})", action.name, arguments.join(", "))
        };
        for param in action.params.iter().rev() {
            step = format!("\\E {} \\in {} : {step}", param.name, param.set);
        }
        text.push_str(&format!("{} == {step}\n", step_operator(&action.name)));
    }
    text.push_str("====\n");
    (name, text)
}

/// What Apalache is asked for `obligation`: the predicate it starts from,
/// the step it takes and how many.
pub fn asked(obligation: Obligation<'_>) -> (String, String, u32) {
    match obligation {
        Obligation::Base => ("Init".to_string(), "Next".to_string(), 0),
        Obligation::Step { action, .. } => (START.to_string(), step_operator(&action.name), 1),
        Obligation::Next { .. } => (START.to_string(), "Next".to_string(), 1),
    }
}

/// Apalache as the checker of an entry's obligations: each one a run of its
/// own at the parameters of the entry's configuration, from the module
/// [`staged_module`] writes, checking [`CHECKED`] in every state of every
/// execution of at most the obligation's steps.
pub struct ApalacheChecker<'a> {
    pub tools: apalache::Tools<'a>,
    /// The runs a lane keeps, asked for each answer first, where the judgement
    /// is given them.
    pub kept: Option<&'a KeptRuns>,
    pub memory: tlc::Memory,
    /// The directory of the modules each run reads: of a models manifest's
    /// entry, those of its unit, a module the manifest imports among them
    /// (`super::units`, docs/adr/0220 and docs/adr/0226).
    pub formal: &'a Path,
    pub module: &'a str,
    /// What a step starts from before the candidates assumed.
    pub start: Start<'a>,
    pub actions: &'a [Action],
    /// The CONSTANTS of the entry's configuration.
    pub constants: String,
}

impl ApalacheChecker<'_> {
    /// Apalache's answer to `obligation` of the candidates `checked`, as it
    /// ended and printed it: what [`Checker::check`] reads, and what the
    /// discharger of an inductive obligation keeps a judgment of
    /// (`super::discharger`).
    pub fn ask(
        &self,
        obligation: Obligation<'_>,
        checked: &[String],
    ) -> Result<apalache::Answer, FormalError> {
        let assumed: &[String] = match obligation {
            Obligation::Base => &[],
            Obligation::Step { assumed, .. } | Obligation::Next { assumed } => assumed,
        };
        let (name, text) = staged_module(self.module, self.start, self.actions, assumed, checked);
        let (init, next, length) = asked(obligation);
        let extra = vec![(format!("{name}.tla"), text)];
        let invariants = [CHECKED.to_string()];
        let _step = progress::step(match checked {
            [only] => format!("{}, {only} alone", obligation.name()),
            _ => format!(
                "{}, {} candidates together",
                obligation.name(),
                checked.len()
            ),
        });
        let asked = apalache::Run {
            tools: self.tools,
            memory: self.memory,
            sources: self.formal,
            extra: &extra,
            module: &name,
            constants: &self.constants,
            init: &init,
            next: &next,
            invariants: &invariants,
            length,
            disabled: apalache::Disabled::Kept,
        };
        kept_runs::apalache_run(self.kept, &asked)
    }
}

impl Checker for ApalacheChecker<'_> {
    fn check(&self, obligation: Obligation<'_>, checked: &[String]) -> Result<Answer, FormalError> {
        let answer = self.ask(obligation, checked)?;
        Ok(match answer.status {
            apalache::HOLDS => Answer::Holds,
            apalache::VIOLATED => Answer::Refuted(answer.output),
            other => Answer::Undecided {
                why: format!("Apalache answered {other}, which judged nothing"),
                output: answer.output,
            },
        })
    }
}

/// What `formal models --record` writes of one entry: the model's place in
/// the manifest, the entry's place in the model, the subset the judge
/// reached, and that of each run without a candidate, each where it reached
/// one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub model: usize,
    pub entry: usize,
    pub subset: Option<Vec<String>>,
    pub needed: Vec<Option<Vec<String>>>,
}

impl Recorded {
    /// What `found` records of the entry at `entry` of the model at `model`.
    pub fn of(model: usize, entry: usize, found: &Found) -> Self {
        Self {
            model,
            entry,
            subset: found.whole.subset().map(<[String]>::to_vec),
            needed: found
                .needed
                .iter()
                .map(|point| point.subset().map(<[String]>::to_vec))
                .collect(),
        }
    }
}

/// `text` with the subset of each entry of `recorded`, and of each of its
/// runs without a candidate, set to what the judge reached, and nothing else
/// of it moved: each list replaced where the entry records one, and written
/// after the entry's last member where it records none, one name to a line.
/// What is written is read back and must be the manifest with those subsets.
pub fn record_subsets(text: &str, recorded: &[Recorded]) -> Result<String, String> {
    let mut expected: Value =
        serde_json::from_str(text).map_err(|e| format!("not a models manifest: {e}"))?;
    let mut written = text.to_string();
    for record in recorded {
        let entry = [
            Step::Key("models"),
            Step::Index(record.model),
            Step::Key("houdini"),
            Step::Index(record.entry),
        ];
        let pointer = format!("/models/{}/houdini/{}", record.model, record.entry);
        if let Some(subset) = &record.subset {
            set_member(&mut expected, &pointer, subset)?;
            written = with_names(&written, &entry, "subset", subset)?;
        }
        for (at, rest) in record.needed.iter().enumerate() {
            let Some(rest) = rest else {
                continue;
            };
            set_member(&mut expected, &format!("{pointer}/needed/{at}"), rest)?;
            let mut run = entry.to_vec();
            run.extend([Step::Key("needed"), Step::Index(at)]);
            written = with_names(&written, &run, "subset", rest)?;
        }
    }
    let read: Value = serde_json::from_str(&written)
        .map_err(|e| format!("the manifest written is no JSON: {e}"))?;
    if read != expected {
        return Err(
            "the manifest written is not the manifest with the subsets recorded".to_string(),
        );
    }
    Ok(written)
}

/// `manifest` with the object at `pointer` given `subset` as its `subset`.
fn set_member(manifest: &mut Value, pointer: &str, subset: &[String]) -> Result<(), String> {
    let object = manifest
        .pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("the manifest holds no entry at {pointer}"))?;
    object.insert("subset".to_string(), Value::from(subset.to_vec()));
    Ok(())
}

/// A step of a path into a JSON text.
#[derive(Debug, Clone, Copy)]
enum Step<'a> {
    Key(&'a str),
    Index(usize),
}

/// A value of a JSON text by where it stands: its first byte and the byte
/// after its last, and the members of an object or the items of an array.
#[derive(Debug)]
struct Spanned {
    start: usize,
    end: usize,
    inner: Inner,
}

#[derive(Debug)]
enum Inner {
    Object(Vec<Member>),
    Array(Vec<Spanned>),
    Scalar,
}

/// A member of an object: its key as written, where its key begins, and its
/// value.
#[derive(Debug)]
struct Member {
    key: String,
    key_at: usize,
    value: Spanned,
}

/// A reader of where each value of a JSON text stands, which a text that is
/// read back as JSON after an edit is held to (`record_subsets`).
struct Scanner<'t> {
    bytes: &'t [u8],
    at: usize,
}

impl<'t> Scanner<'t> {
    /// The one value `text` holds.
    fn document(text: &'t str) -> Result<Spanned, String> {
        let mut scanner = Scanner {
            bytes: text.as_bytes(),
            at: 0,
        };
        let value = scanner.value()?;
        scanner.space();
        if scanner.at != scanner.bytes.len() {
            return Err(scanner.wrong("the end of the text"));
        }
        Ok(value)
    }

    fn wrong(&self, wanted: &str) -> String {
        format!("the manifest's text has no {wanted} at byte {}", self.at)
    }

    fn space(&mut self) {
        while self
            .bytes
            .get(self.at)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            self.at += 1;
        }
    }

    /// Whether the next byte but space is `byte`, taken where it is.
    fn take(&mut self, byte: u8) -> bool {
        self.space();
        if self.bytes.get(self.at) == Some(&byte) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> Result<Spanned, String> {
        self.space();
        let start = self.at;
        let inner = match self.bytes.get(self.at).copied() {
            Some(b'{') => {
                self.at += 1;
                let mut members = Vec::new();
                if !self.take(b'}') {
                    loop {
                        self.space();
                        let key_at = self.at;
                        let key = self.string()?;
                        if !self.take(b':') {
                            return Err(self.wrong("':'"));
                        }
                        let value = self.value()?;
                        members.push(Member { key, key_at, value });
                        if self.take(b',') {
                            continue;
                        }
                        if self.take(b'}') {
                            break;
                        }
                        return Err(self.wrong("',' or '}'"));
                    }
                }
                Inner::Object(members)
            }
            Some(b'[') => {
                self.at += 1;
                let mut items = Vec::new();
                if !self.take(b']') {
                    loop {
                        items.push(self.value()?);
                        if self.take(b',') {
                            continue;
                        }
                        if self.take(b']') {
                            break;
                        }
                        return Err(self.wrong("',' or ']'"));
                    }
                }
                Inner::Array(items)
            }
            Some(b'"') => {
                self.string()?;
                Inner::Scalar
            }
            Some(_) => {
                while self.bytes.get(self.at).copied().is_some_and(|byte| {
                    !byte.is_ascii_whitespace() && !matches!(byte, b',' | b']' | b'}' | b':')
                }) {
                    self.at += 1;
                }
                if self.at == start {
                    return Err(self.wrong("a value"));
                }
                Inner::Scalar
            }
            None => return Err(self.wrong("a value")),
        };
        Ok(Spanned {
            start,
            end: self.at,
            inner,
        })
    }

    /// A string, its text as written between its quotes.
    fn string(&mut self) -> Result<String, String> {
        if self.bytes.get(self.at) != Some(&b'"') {
            return Err(self.wrong("a string"));
        }
        self.at += 1;
        let begin = self.at;
        loop {
            match self.bytes.get(self.at) {
                Some(b'\\') => self.at += 2,
                Some(b'"') => break,
                Some(_) => self.at += 1,
                None => return Err(self.wrong("the end of a string")),
            }
        }
        let text = String::from_utf8_lossy(&self.bytes[begin..self.at]).into_owned();
        self.at += 1;
        Ok(text)
    }
}

/// The spaces a line of `text` begins with, the line `at` is on.
fn indentation(text: &str, at: usize) -> String {
    let line = text[..at].rfind('\n').map_or(0, |newline| newline + 1);
    text[line..at]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

/// `names` as a JSON list, one to a line under `indent`.
fn names_array(names: &[String], indent: &str) -> String {
    if names.is_empty() {
        return "[]".to_string();
    }
    let items: Vec<String> = names
        .iter()
        .map(|name| format!("{indent}  {}", Value::from(name.as_str())))
        .collect();
    format!("[\n{}\n{indent}]", items.join(",\n"))
}

/// `text` with the member `key` of the object at `path` set to `names`:
/// its value replaced where it has one, else written after the object's last
/// member, at that member's indentation.
fn with_names(
    text: &str,
    path: &[Step<'_>],
    key: &str,
    names: &[String],
) -> Result<String, String> {
    let root = Scanner::document(text)?;
    let mut at = &root;
    for step in path {
        let next = match (step, &at.inner) {
            (Step::Key(wanted), Inner::Object(members)) => members
                .iter()
                .find(|member| member.key == *wanted)
                .map(|member| &member.value),
            (Step::Index(index), Inner::Array(items)) => items.get(*index),
            _ => None,
        };
        at = next.ok_or_else(|| format!("the manifest's text holds nothing at {step:?}"))?;
    }
    let Inner::Object(members) = &at.inner else {
        return Err("the manifest's text holds no entry there".to_string());
    };
    let mut written = text.to_string();
    match members.iter().find(|member| member.key == key) {
        Some(member) => {
            let indent = indentation(text, member.key_at);
            written.replace_range(
                member.value.start..member.value.end,
                &names_array(names, &indent),
            );
        }
        None => {
            let last = members
                .last()
                .ok_or_else(|| "the manifest's entry is empty".to_string())?;
            let indent = indentation(text, last.key_at);
            written.insert_str(
                last.value.end,
                &format!(
                    ",\n{indent}{}: {}",
                    Value::from(key),
                    names_array(names, &indent)
                ),
            );
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::WorkDir;
    use serde_json::json;
    use std::sync::Condvar;
    use std::time::Duration;

    type State = (i64, i64);

    const INIT: State = (0, 0);

    fn holds(candidate: &str, (x, y): State) -> bool {
        match candidate {
            "Same" => x == y,
            "XAtLeastZero" => x >= 0,
            "XAtMostThree" => x <= 3,
            "YAtMostThree" => y <= 3,
            "NotTwo" => x != 2,
            "NotThree" => y != 3,
            "YIsOne" => y == 1,
            "XIsZero" => x == 0,
            other => panic!("no candidate {other}"),
        }
    }

    /// The state a step of \`action\` takes \`(x, y)\` to, where it can be taken.
    fn step(action: &str, (x, y): State) -> Option<State> {
        match action {
            "Up" => (x < 3).then_some((x + 1, y + 1)),
            "Reset" => Some(INIT),
            "Jump" => Some((x + 2, y + 2)),
            other => panic!("no action {other}"),
        }
    }

    /// A checker that decides each obligation by visiting every state of a
    /// box: `Next` is the actions declared and `hidden`; `undecided` names the
    /// actions it judges nothing of, saying which; an inconsistent one refutes
    /// every pair of candidates and holds each alone. It counts the checks it
    /// is asked, from every thread.
    #[derive(Default)]
    struct Fake {
        hidden: Vec<&'static str>,
        undecided: Vec<&'static str>,
        inconsistent: bool,
        calls: AtomicUsize,
    }

    impl Fake {
        fn broken(&self, actions: &[&str], assumed: &[String], checked: &[String]) -> Answer {
            for x in -1..=5 {
                for y in -1..=5 {
                    let from = (x, y);
                    if !assumed.iter().all(|candidate| holds(candidate, from)) {
                        continue;
                    }
                    for action in actions {
                        let Some(to) = step(action, from) else {
                            continue;
                        };
                        if let Some(out) = checked.iter().find(|c| !holds(c, to)) {
                            return Answer::Refuted(format!("{from:?} -> {to:?} breaks {out}"));
                        }
                    }
                }
            }
            Answer::Holds
        }
    }

    impl Checker for Fake {
        fn check(
            &self,
            obligation: Obligation<'_>,
            checked: &[String],
        ) -> Result<Answer, FormalError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.inconsistent {
                return Ok(if checked.len() > 1 {
                    Answer::Refuted("together".to_string())
                } else {
                    Answer::Holds
                });
            }
            Ok(match obligation {
                Obligation::Base => match checked.iter().find(|c| !holds(c, INIT)) {
                    Some(out) => Answer::Refuted(format!("{INIT:?} breaks {out}")),
                    None => Answer::Holds,
                },
                Obligation::Step { action, assumed } => {
                    if self.undecided.contains(&action.name.as_str()) {
                        Answer::Undecided {
                            why: "Apalache answered 255, which judged nothing".to_string(),
                            output: format!("a type error of {}", action.name),
                        }
                    } else {
                        self.broken(&[action.name.as_str()], assumed, checked)
                    }
                }
                Obligation::Next { assumed } => {
                    let mut every = vec!["Up", "Reset"];
                    every.extend(&self.hidden);
                    self.broken(&every, assumed, checked)
                }
            })
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_string()).collect()
    }

    fn actions_named(named: &[&str]) -> Vec<Action> {
        named
            .iter()
            .map(|name| serde_json::from_value(json!({ "name": name })).expect("an action"))
            .collect()
    }

    fn actions() -> Vec<Action> {
        actions_named(&["Up", "Reset"])
    }

    fn jobs(count: usize) -> NonZeroUsize {
        NonZeroUsize::new(count).expect("at least one")
    }

    /// The fixed point of `candidates` over `Up` and `Reset`, four checks at
    /// once.
    fn reached(candidates: &[&str], checker: &Fake) -> FixedPoint {
        fixed_point(&names(candidates), &actions(), checker, jobs(4)).expect("a fixed point")
    }

    /// Turns red if a set that is inductive loses a candidate, takes more
    /// than the base, one round and the check of \`Next\`, or is asked of each
    /// candidate alone where they hold together.
    #[test]
    fn an_inductive_set_is_its_own_fixed_point_in_one_round() {
        let checker = Fake::default();
        let point = reached(&["Same", "XAtLeastZero", "XAtMostThree"], &checker);
        assert_eq!(
            point,
            FixedPoint::Reached {
                subset: names(&["Same", "XAtLeastZero", "XAtMostThree"]),
                refuted: Vec::new(),
                rounds: 1,
            }
        );
        assert_eq!(
            checker.calls.load(Ordering::SeqCst),
            4,
            "the base, Up, Reset and Next, once each"
        );
    }

    /// Turns red if a candidate a step breaks is kept, or is said to be
    /// refuted by another obligation or round than the one that broke it.
    #[test]
    fn one_candidate_a_step_breaks_is_dropped_and_the_rest_kept() {
        let point = reached(
            &["Same", "XAtLeastZero", "XAtMostThree", "NotTwo"],
            &Fake::default(),
        );
        let FixedPoint::Reached {
            subset,
            refuted,
            rounds,
        } = &point
        else {
            panic!("a fixed point is reached: {point:?}");
        };
        assert_eq!(subset, &names(&["Same", "XAtLeastZero", "XAtMostThree"]));
        assert_eq!(*rounds, 2);
        assert_eq!(refuted.len(), 1);
        assert_eq!(refuted[0].candidate, "NotTwo");
        assert_eq!(refuted[0].round, 1);
        assert_eq!(refuted[0].obligation, "a step of Up");
        assert_eq!(refuted[0].counterexample, "(1, 1) -> (2, 2) breaks NotTwo");
    }

    /// Turns red if a round drops what it refutes before the round ends (so
    /// the order of the candidates moves the answer), or stops before the
    /// round that refutes nothing.
    #[test]
    fn a_candidate_dropped_takes_the_one_it_kept_inductive_with_it() {
        let candidates = [
            "Same",
            "XAtLeastZero",
            "XAtMostThree",
            "YAtMostThree",
            "NotTwo",
            "NotThree",
        ];
        let point = reached(&candidates, &Fake::default());
        let FixedPoint::Reached {
            subset,
            refuted,
            rounds,
        } = &point
        else {
            panic!("a fixed point is reached: {point:?}");
        };
        assert_eq!(
            subset,
            &names(&["Same", "XAtLeastZero", "XAtMostThree", "YAtMostThree"])
        );
        assert_eq!(*rounds, 3);
        let dropped: Vec<(&str, usize)> = refuted
            .iter()
            .map(|out| (out.candidate.as_str(), out.round))
            .collect();
        assert_eq!(dropped, [("NotTwo", 1), ("NotThree", 2)]);
        let mut reversed = candidates;
        reversed.reverse();
        let backwards = reached(&reversed, &Fake::default());
        let mut subset_backwards = backwards.subset().expect("a fixed point").to_vec();
        subset_backwards.reverse();
        assert_eq!(&subset_backwards, subset, "the order of the candidates");
    }

    /// Turns red if a candidate an initial state violates survives the base,
    /// or an empty set is checked against a step.
    #[test]
    fn a_set_none_of_which_holds_ends_empty() {
        let checker = Fake::default();
        let point = reached(&["YIsOne", "XIsZero"], &checker);
        let FixedPoint::Reached {
            subset, refuted, ..
        } = &point
        else {
            panic!("a fixed point is reached: {point:?}");
        };
        assert!(subset.is_empty());
        let dropped: Vec<(&str, usize, &str)> = refuted
            .iter()
            .map(|out| (out.candidate.as_str(), out.round, out.obligation.as_str()))
            .collect();
        assert_eq!(
            dropped,
            [("YIsOne", 0, "the base"), ("XIsZero", 1, "a step of Up")]
        );
        assert_eq!(
            checker.calls.load(Ordering::SeqCst),
            3 + 2,
            "the base together and each alone, then Up and Reset of what the base left; \
             nothing of an empty set"
        );
    }

    /// Turns red if the subset reached is not checked against \`Next\` itself.
    #[test]
    fn a_step_of_next_no_action_declared_takes_is_unjudged() {
        let checker = Fake {
            hidden: vec!["Jump"],
            ..Fake::default()
        };
        let point = reached(&["Same", "XAtLeastZero", "XAtMostThree"], &checker);
        let FixedPoint::Unjudged {
            obligation, why, ..
        } = &point
        else {
            panic!("Next is not the actions declared: {point:?}");
        };
        assert_eq!(obligation, "a step of Next");
        assert!(why.contains("not Next's"), "{why}");
    }

    /// Turns red if an answer that judged nothing is read as one that did.
    #[test]
    fn an_obligation_judged_nothing_of_leaves_the_fixed_point_unjudged() {
        let checker = Fake {
            undecided: vec!["Reset"],
            ..Fake::default()
        };
        let point = reached(&["Same", "XAtLeastZero"], &checker);
        assert_eq!(
            point,
            FixedPoint::Unjudged {
                obligation: "a step of Reset".to_string(),
                why: "Apalache answered 255, which judged nothing".to_string(),
                output: "a type error of Reset".to_string(),
            }
        );
        let inconsistent = Fake {
            inconsistent: true,
            ..Fake::default()
        };
        let point = reached(&["Same", "XAtLeastZero"], &inconsistent);
        let FixedPoint::Unjudged {
            obligation, why, ..
        } = &point
        else {
            panic!("an inconsistent checker: {point:?}");
        };
        assert_eq!(obligation, "the base");
        assert!(why.contains("none of them alone"), "{why}");
    }

    /// Turns red if the subset, the rounds, or what dropped each candidate,
    /// with which counterexample, moves with the checks made at once.
    #[test]
    fn the_fixed_point_and_what_dropped_each_candidate_do_not_depend_on_the_jobs() {
        let sets: [&[&str]; 3] = [
            &[
                "Same",
                "XAtLeastZero",
                "XAtMostThree",
                "YAtMostThree",
                "NotTwo",
                "NotThree",
            ],
            &["YIsOne", "XIsZero"],
            &["Same", "XAtLeastZero", "NotTwo"],
        ];
        for candidates in sets {
            let one = fixed_point(&names(candidates), &actions(), &Fake::default(), jobs(1))
                .expect("a fixed point");
            for count in [2, 3, 8] {
                for _ in 0..16 {
                    let many = fixed_point(
                        &names(candidates),
                        &actions(),
                        &Fake::default(),
                        jobs(count),
                    )
                    .expect("a fixed point");
                    assert_eq!(many, one, "{candidates:?} at {count} checks at once");
                }
            }
        }
    }

    /// Turns red if a candidate that more than one action refutes is said to
    /// be dropped by another than the first of them in the actions' order, as
    /// whichever check ends first would have it.
    #[test]
    fn a_candidate_two_actions_refute_is_dropped_by_the_first_declared() {
        for (declared, by, counterexample) in [
            (
                ["Up", "Jump"],
                "a step of Up",
                "(1, 1) -> (2, 2) breaks NotTwo",
            ),
            (
                ["Jump", "Up"],
                "a step of Jump",
                "(0, 0) -> (2, 2) breaks NotTwo",
            ),
        ] {
            let point = fixed_point(
                &names(&["Same", "XAtLeastZero", "NotTwo"]),
                &actions_named(&declared),
                &Fake::default(),
                jobs(4),
            )
            .expect("a fixed point");
            let FixedPoint::Reached {
                subset,
                refuted,
                rounds,
            } = &point
            else {
                panic!("a fixed point is reached: {point:?}");
            };
            assert_eq!(subset, &names(&["Same", "XAtLeastZero"]));
            assert_eq!(*rounds, 2);
            assert_eq!(refuted.len(), 1, "{refuted:?}");
            assert_eq!(
                (
                    refuted[0].obligation.as_str(),
                    refuted[0].counterexample.as_str()
                ),
                (by, counterexample),
                "{declared:?}"
            );
        }
    }

    /// Turns red if the obligation a fixed point is unjudged at moves with
    /// the order the checks end in, rather than being the first, in the
    /// actions' order, of those that judged nothing, or if a check is begun
    /// after that one.
    #[test]
    fn the_obligation_reported_unjudged_is_the_first_in_order() {
        for count in [1, 2, 4] {
            for _ in 0..16 {
                let checker = Fake {
                    undecided: vec!["Up", "Reset"],
                    ..Fake::default()
                };
                let point = fixed_point(
                    &names(&["Same", "XAtLeastZero"]),
                    &actions(),
                    &checker,
                    jobs(count),
                )
                .expect("judged");
                assert_eq!(
                    point,
                    FixedPoint::Unjudged {
                        obligation: "a step of Up".to_string(),
                        why: "Apalache answered 255, which judged nothing".to_string(),
                        output: "a type error of Up".to_string(),
                    },
                    "at {count} checks at once"
                );
                if count == 1 {
                    assert_eq!(
                        checker.calls.load(Ordering::SeqCst),
                        2,
                        "the base and Up: no check is begun after the first that judged nothing"
                    );
                }
            }
        }
    }

    /// A checker that holds each check of a step until another check of a
    /// step has been made beside it, or a while has passed, and keeps the
    /// most it saw made at once.
    #[derive(Default)]
    struct Overlapping {
        fake: Fake,
        /// The checks of a step being made, and the most at once.
        at_once: Mutex<(usize, usize)>,
        met: Condvar,
    }

    impl Checker for Overlapping {
        fn check(
            &self,
            obligation: Obligation<'_>,
            checked: &[String],
        ) -> Result<Answer, FormalError> {
            if let Obligation::Step { .. } = obligation {
                let mut held = self.at_once.lock().unwrap_or_else(PoisonError::into_inner);
                held.0 += 1;
                held.1 = held.1.max(held.0);
                self.met.notify_all();
                let (mut held, _) = self
                    .met
                    .wait_timeout_while(held, Duration::from_secs(5), |held| held.1 < 2)
                    .unwrap_or_else(PoisonError::into_inner);
                held.0 -= 1;
            }
            self.fake.check(obligation, checked)
        }
    }

    /// Turns red if the checks of a round are made one after another, or
    /// more of them at once than the jobs given.
    #[test]
    fn the_checks_of_a_round_are_made_at_once_and_no_more_than_the_jobs() {
        let checker = Overlapping::default();
        let point = fixed_point(
            &names(&["Same", "XAtLeastZero"]),
            &actions_named(&["Up", "Reset", "Jump"]),
            &checker,
            jobs(2),
        )
        .expect("a fixed point");
        assert_eq!(point.subset(), Some(&names(&["Same", "XAtLeastZero"])[..]));
        let (_, most) = *checker
            .at_once
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        assert_eq!(most, 2, "three steps, two at once");
    }

    /// Turns red if `auto` makes more checks at once than the judge was
    /// given processors, or than it was given `AUTO_MB_PER_RUN` of memory
    /// for, if a count is not taken as given, or if the memory is not divided
    /// among the checks, never under the floor.
    #[test]
    fn the_checks_at_once_are_bounded_by_the_processors_and_the_memory() {
        let given = |workers: usize, total: u64| tlc::Resources {
            workers: jobs(workers),
            memory: tlc::Memory::of_total(total),
        };
        let budget = |count: usize, total: u64| Budget {
            jobs: jobs(count),
            memory: tlc::Memory::of_total(total),
        };
        assert_eq!(Budget::within(Jobs::Auto, given(8, 16384)), budget(4, 4096));
        assert_eq!(Budget::within(Jobs::Auto, given(2, 16384)), budget(2, 8192));
        assert_eq!(Budget::within(Jobs::Auto, given(8, 1024)), budget(1, 1024));
        assert_eq!(
            Budget::within(Jobs::Count(jobs(3)), given(1, 12288)),
            budget(3, 4096)
        );
        assert_eq!(
            Budget::within(Jobs::Count(jobs(8)), given(8, 1024)),
            budget(8, tlc::MEMORY_FLOOR_MB),
            "never under the floor"
        );
    }

    fn entry(value: Value) -> Houdini {
        serde_json::from_value(value).expect("an entry")
    }

    fn counter() -> Value {
        json!({
            "config": "Counter.cfg",
            "types": "AnyState",
            "actions": [{"name": "Up"}, {"name": "Reset"}],
            "candidates": ["Same", "XAtLeastZero", "XAtMostThree", "YAtMostThree", "NotTwo"],
            "properties": ["YAtMostThree", "NotTwo"],
            "subset": ["Same", "XAtLeastZero", "XAtMostThree", "YAtMostThree"],
            "needed": [{"without": "Same", "subset": ["XAtLeastZero", "XAtMostThree"]}]
        })
    }

    fn found_of(entry: &Houdini) -> Found {
        run(entry, &Fake::default(), jobs(4)).expect("found")
    }

    /// Turns red if a subset recorded as the judge reaches it is refused, or
    /// one that is not the fixed point, or a run without a candidate that
    /// takes no other with it, is not.
    #[test]
    fn a_recorded_subset_is_judged_against_the_fixed_point() {
        let declared = entry(counter());
        let found = found_of(&declared);
        assert_eq!(judged(&declared, &found, false), Vec::<String>::new());
        let mut stale = counter();
        stale["subset"] = json!(["Same", "XAtLeastZero", "XAtMostThree", "NotTwo"]);
        let stale = entry(stale);
        assert_eq!(
            judged(&stale, &found_of(&stale), false),
            [
                "the subset recorded is no longer the fixed point: ['NotTwo'] recorded and \
              refuted, ['YAtMostThree'] inductive and not recorded"
            ]
        );
        assert_eq!(
            judged(&stale, &found_of(&stale), true),
            Vec::<String>::new()
        );
        let mut needless = counter();
        needless["needed"] = json!([{
            "without": "XAtLeastZero",
            "subset": ["Same", "XAtMostThree", "YAtMostThree"]
        }]);
        let needless = entry(needless);
        assert_eq!(
            judged(&needless, &found_of(&needless), false),
            [
                "without XAtLeastZero: every other candidate of the subset stays inductive, so \
              XAtLeastZero is needed by none"
            ]
        );
        let mut unrecorded = counter();
        unrecorded
            .as_object_mut()
            .expect("an object")
            .remove("subset");
        let unrecorded = entry(unrecorded);
        assert_eq!(
            judged(&unrecorded, &found_of(&unrecorded), false),
            [
                "records no subset, and the fixed point is ['Same', 'XAtLeastZero', \
              'XAtMostThree', 'YAtMostThree']"
            ]
        );
    }

    /// Turns red if a property in the subset is not told as holding for every
    /// length, or one refuted is told without what refuted it.
    #[test]
    fn a_property_is_told_held_where_it_stays_and_refuted_where_it_is_dropped() {
        let declared = entry(counter());
        let found = found_of(&declared);
        assert_eq!(
            properties_told(&declared, &found),
            [
                (
                    "     YAtMostThree holds for every length at Counter.cfg".to_string(),
                    None
                ),
                (
                    "     NotTwo is not judged: refuted by a step of Up in round 1".to_string(),
                    Some("(1, 1) -> (2, 2) breaks NotTwo".to_string())
                ),
            ]
        );
        assert_eq!(
            summary(&declared, &found),
            "4 of 5 candidate(s) inductive at Counter.cfg, the fixed point in 2 round(s); \
             without Same, 2 of the rest"
        );
    }

    /// Turns red if the module a check reads assumes or checks other than the
    /// candidates it is given, or quantifies a parameter other than as Next
    /// does.
    #[test]
    fn the_staged_module_starts_from_the_types_and_the_candidates_assumed() {
        let actions: Vec<Action> = serde_json::from_value(json!([
            {"name": "Up"},
            {"name": "Pick", "params": [{"name": "p", "set": "S"}, {"name": "q", "set": "T"}]}
        ]))
        .expect("actions");
        let typed = Start {
            gen: None,
            variables: &[],
            types: Some("AnyState"),
        };
        let (name, text) = staged_module(
            "Counter",
            typed,
            &actions,
            &names(&["A", "B"]),
            &names(&["A"]),
        );
        assert_eq!(name, "CounterHoudini");
        assert_eq!(
            text,
            "---- MODULE CounterHoudini ----\nEXTENDS Counter\n\
             HoudiniStart ==\n    /\\ AnyState\n    /\\ A\n    /\\ B\n\
             HoudiniChecked == A\n\
             HoudiniStepUp == Up\n\
             HoudiniStepPick == \\E p \\in S : \\E q \\in T : Pick(p, q)\n\
             ====\n"
        );
        let none = Start {
            gen: None,
            variables: &[],
            types: None,
        };
        let (_, bare) = staged_module("Counter", none, &actions[..1], &[], &[]);
        assert!(
            bare.contains("HoudiniStart == TRUE\nHoudiniChecked == TRUE\n"),
            "{bare}"
        );
        let up = &actions[0];
        assert_eq!(
            asked(Obligation::Base),
            ("Init".to_string(), "Next".to_string(), 0)
        );
        assert_eq!(
            asked(Obligation::Step {
                action: up,
                assumed: &[]
            }),
            ("HoudiniStart".to_string(), "HoudiniStepUp".to_string(), 1)
        );
        assert_eq!(
            asked(Obligation::Next { assumed: &[] }),
            ("HoudiniStart".to_string(), "Next".to_string(), 1)
        );
    }

    /// An entry that gives a bound starts a step from every variable of the
    /// module any value of its type, by Apalache's `Gen` in the module the
    /// judge writes, so the model reads no module of Apalache's for it. Turns
    /// red if a variable is left out, the bound is not the entry's, the
    /// written module does not read `Gen`, or one with no bound does.
    #[test]
    fn a_bound_starts_a_step_from_every_variable_any_value_of_its_type() {
        let declared = entry(json!({
            "config": "Counter.cfg",
            "gen": 2,
            "actions": [{"name": "Up"}],
            "candidates": ["Same"]
        }));
        let variables = names(&["x", "y"]);
        let (_, text) = staged_module(
            "Counter",
            Start::of(&declared, &variables),
            &declared.actions,
            &names(&["Same"]),
            &names(&["Same"]),
        );
        assert_eq!(
            text,
            "---- MODULE CounterHoudini ----\nEXTENDS Counter, Apalache\n\
             HoudiniStart ==\n    /\\ x = Gen(2)\n    /\\ y = Gen(2)\n    /\\ Same\n\
             HoudiniChecked == Same\n\
             HoudiniStepUp == Up\n\
             ====\n"
        );
        let unbounded = entry(counter());
        let (_, text) = staged_module(
            "Counter",
            Start::of(&unbounded, &variables),
            &unbounded.actions,
            &[],
            &[],
        );
        assert!(text.contains("EXTENDS Counter\n"), "{text}");
        assert!(!text.contains("Gen("), "{text}");
    }

    const UNRECORDED: &str = r#"{
  "v": 1,
  "models": [
    {
      "module": "Counter",
      "houdini": [
        {
          "config": "Counter.cfg",
          "candidates": ["A", "B"],
          "needed": [
            {
              "without": "A"
            }
          ]
        }
      ]
    }
  ]
}
"#;

    const RECORDED: &str = r#"{
  "v": 1,
  "models": [
    {
      "module": "Counter",
      "houdini": [
        {
          "config": "Counter.cfg",
          "candidates": ["A", "B"],
          "needed": [
            {
              "without": "A",
              "subset": [
                "B"
              ]
            }
          ],
          "subset": [
            "A",
            "B"
          ]
        }
      ]
    }
  ]
}
"#;

    /// Turns red if recording moves anything of the manifest but the subsets,
    /// or writes a subset where it already records one rather than over it.
    #[test]
    fn recording_writes_each_subset_and_moves_nothing_else() {
        let record = Recorded {
            model: 0,
            entry: 0,
            subset: Some(names(&["A", "B"])),
            needed: vec![Some(names(&["B"]))],
        };
        let written = record_subsets(UNRECORDED, std::slice::from_ref(&record)).expect("written");
        assert_eq!(written, RECORDED);
        assert_eq!(
            record_subsets(&written, std::slice::from_ref(&record)).expect("written again"),
            RECORDED,
            "a subset recorded is written over"
        );
        let shrunk = Recorded {
            subset: Some(names(&["B"])),
            ..record.clone()
        };
        let over = record_subsets(RECORDED, &[shrunk]).expect("written over");
        assert_eq!(
            over,
            RECORDED.replace(
                "\"subset\": [\n            \"A\",\n            \"B\"\n          ]",
                "\"subset\": [\n            \"B\"\n          ]"
            )
        );
        let unjudged = Recorded {
            subset: None,
            needed: vec![None],
            ..record.clone()
        };
        assert_eq!(
            record_subsets(UNRECORDED, &[unjudged]).expect("nothing written"),
            UNRECORDED
        );
        let elsewhere = Recorded { entry: 1, ..record };
        assert!(record_subsets(UNRECORDED, &[elsewhere]).is_err());
    }

    const COUNTER: &str = "---- MODULE Counter ----\n\
        EXTENDS Integers\n\
        VARIABLES x, y\n\
        Init == x = 0 /\\ y = 0\n\
        Up == x < 3 /\\ x' = x + 1 /\\ y' = y + 1\n\
        Reset == x' = 0 /\\ y' = 0\n\
        Next == Up \\/ Reset\n\
        AnyState == x \\in Int /\\ y \\in Int\n\
        Same == x = y\n\
        XAtLeastZero == x >= 0\n\
        XAtMostThree == x <= 3\n\
        YAtMostThree == y <= 3\n\
        NotTwo == x # 2\n\
        ====\n";

    fn counter_problems(houdini: Value) -> Vec<String> {
        counter_problems_as(houdini, Records::Read)
    }

    fn counter_problems_as(houdini: Value, records: Records) -> Vec<String> {
        let dir = WorkDir::new("test-houdini").expect("a working directory");
        std::fs::write(dir.path().join("Counter.tla"), COUNTER).expect("written");
        std::fs::write(
            dir.path().join("Counter.cfg"),
            "INIT Init\nNEXT Next\nINVARIANTS\n    YAtMostThree\n    NotTwo\n",
        )
        .expect("written");
        let manifest: Manifest = serde_json::from_value(json!({"v": 1, "models": [{
            "module": "Counter",
            "runs": [{"config": "Counter.cfg", "expect": "holds", "states": 4}],
            "houdini": [houdini]
        }]}))
        .expect("a manifest");
        declared(&manifest, dir.path(), records)
    }

    /// Turns red if an entry the judge can run is refused, or one it cannot
    /// run, or whose record could not be the fixed point, is not.
    #[test]
    fn an_entry_is_declared_whole_or_refused_for_what_it_lacks() {
        assert_eq!(counter_problems(counter()), Vec::<String>::new());
        fn refused(change: impl FnOnce(&mut Value), problem: &str) {
            let mut value = counter();
            change(&mut value);
            let problems = counter_problems(value);
            assert!(
                problems
                    .iter()
                    .any(|said| said.starts_with("Counter: ") && said.contains(problem)),
                "{problem}: {problems:?}"
            );
        }
        refused(
            |v| v["candidates"] = json!(["Same", "Same", "Absent"]),
            "names candidates twice: ['Same']",
        );
        refused(
            |v| v["candidates"] = json!(["Same", "Absent"]),
            "the candidate Absent is defined by no module Counter reads",
        );
        refused(
            |v| v["actions"] = json!([{"name": "Up", "params": [{"name": "p", "set": "S"}]}]),
            "the action Up is given 1 argument(s), and is defined with 0",
        );
        refused(|v| v["actions"] = json!([]), "declares no action of Next");
        refused(
            |v| v["types"] = json!("Same"),
            "Same gives every variable its type and is a candidate: the types are assumed of \
             every state a step starts from, and are never dropped",
        );
        refused(
            |v| v["properties"] = json!(["Same"]),
            "the property Same is checked by no holding run of Counter",
        );
        refused(
            |v| v["subset"] = json!(["XAtLeastZero", "Same"]),
            "its subset lists its candidates otherwise than once each, in the candidates' order",
        );
        refused(
            |v| v["needed"] = json!([]),
            "names no run with a candidate of its subset taken out: a subset no candidate of \
             which another needs shows nothing Houdini decides (docs/adr/0115, D5)",
        );
        refused(
            |v| v["needed"][0]["without"] = json!("NotTwo"),
            "the run without NotTwo: NotTwo is not in the subset, so taking it out shows \
             nothing needed",
        );
        refused(
            |v| v["needed"][0]["subset"] = json!(["XAtLeastZero", "XAtMostThree", "YAtMostThree"]),
            "the run without Same: records every other candidate of the subset, so Same is \
             needed by none",
        );
        refused(
            |v| v["module"] = json!("Absent"),
            "no Absent.tla beside the manifest",
        );
        refused(
            |v| v["config"] = json!("Absent.cfg"),
            "declared, and no such file",
        );
        refused(|v| v["stray"] = json!(1), "unknown keys ['stray']");
        refused(
            |v| v["gen"] = json!(0),
            "gives gen 0, which gives no sequence or set of a variable an element: a step \
             would start from fewer states than the types allow",
        );
        let mut bounded = counter();
        bounded["gen"] = json!(1);
        assert_eq!(counter_problems(bounded), Vec::<String>::new());
    }

    /// A judgement that writes the subsets (`--record`) still refuses what no
    /// record answers. Turns red if it refuses a subset absent or stale, which
    /// it writes, or lets through a property no holding run checks, which the
    /// judgement of theorems refuses.
    #[test]
    fn a_judgement_that_writes_the_subsets_refuses_every_other_problem() {
        let mut unrecorded = counter();
        unrecorded
            .as_object_mut()
            .expect("an object")
            .remove("subset");
        unrecorded["needed"][0]
            .as_object_mut()
            .expect("an object")
            .remove("subset");
        assert!(
            counter_problems_as(unrecorded.clone(), Records::Read)
                .iter()
                .any(|said| said.contains("records no subset")),
            "a judgement that reads the subsets refuses one absent"
        );
        assert_eq!(
            counter_problems_as(unrecorded.clone(), Records::Written),
            Vec::<String>::new()
        );
        let mut unchecked = unrecorded;
        unchecked["properties"] = json!(["Same"]);
        assert_eq!(
            counter_problems_as(unchecked, Records::Written),
            [
                "Counter: Counter.cfg [Houdini of Counter]: the property Same is checked by no \
              holding run of Counter"
            ]
        );
    }
}
