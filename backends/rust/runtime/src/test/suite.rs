// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A test suite of the test profile as its runner reads it
//! (docs/SCE_TEST_PROFILE.md §4.11, §11.7, §11.8, §12.2): the test cases in run
//! order, each with its guard and the selection that runs it in a world of the
//! suite's features, and the suite's module parameters; and the runner, which
//! runs the cases a world selects one at a time, in that order.
//!
//! The tables are generated from the `test-case` and `test-suite` documents (a
//! case's configuration from its `test-configuration`). They are data: what a
//! case does is its components' machines, which the run drives
//! ([`super::TestCaseRun`]). The runner is a library function, with no `main`:
//! a generated or hand-written test calls it with the system adapters that play
//! the SUT ([`run_suite`]), or with the recorded input trace of each test case
//! ([`run_suite_with_traces`]), which the program of a generated suite does
//! ([`super::runner`]).

use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, PoisonError};

use super::crossing::Codecs;
use super::module_parameters::ModuleParameters;
use super::port::Duration;
use super::recorder::RecordingAdapter;
use super::run::{
    Configuration, LogKind, LogRecord, MachineFactory, SystemAdapter, TestCaseResult, TestCaseRun,
    MTC_NAME,
};
use super::test_log::{TestLogEvent, TestLogRecord};
use super::trace::{InputReader, Trace, TraceAdapter, TraceRefusal};
use super::verdict::Verdict;

/// The features a world of a suite's feature model enables (ADR 0057 §2): a
/// configuration of the model, closed under its `requires` edges.
pub type Features = BTreeSet<String>;

/// Whether `world` enables `feature`: the one test a selection is made of.
pub fn enabled(world: &Features, feature: &str) -> bool {
    world.contains(feature)
}

/// A `test-case` (§11.7): its name and what it runs in.
///
/// The configuration and the machines of its components are its
/// configuration's; the module parameters are the ids every component of the
/// configuration reads, which the suite must give.
#[derive(Clone)]
pub struct TestCase {
    /// The test case's name in the suite and in the test log.
    pub name: String,
    /// The configuration it runs.
    pub configuration: Configuration,
    /// The machines of the configuration's component types.
    pub machines: MachineFactory,
    /// The ids of the module parameters its components read.
    pub module_parameters: Vec<String>,
    /// The reader of its configuration's inputs, which a trace replayed for it
    /// is read with ([`run_suite_with_traces`]): which records each system port
    /// takes, and each record's value from its canonical form.
    pub inputs: InputReader,
    /// The codec door of its configuration (docs/adr/0102, section 2.2): the
    /// decode and the encode of each codec type its system ports carry,
    /// [`Codecs::NONE`] where they carry none.
    pub codecs: Codecs,
}

/// A selection (§11.8): whether a world of the suite's features runs a test
/// case. A condition of ADR 0057's grammar, lowered to the features it names.
pub type Selection = fn(&Features) -> bool;

/// One `<sce:execute>` (§11.8, P11): a test case, its guard, and its selection.
#[derive(Clone)]
pub struct Execute {
    /// The test case.
    pub test_case: TestCase,
    /// The guard: the test case's time limit, if it has one.
    pub guard: Option<Duration>,
    /// The selection, or none for a test case every world runs.
    pub selection: Option<Selection>,
}

/// A `test-suite` (§11.8): its test cases in run order and its module
/// parameters at their defaults.
#[derive(Clone, Default)]
pub struct Suite {
    /// The suite's name.
    pub name: String,
    /// The module parameters at their defaults.
    pub module_parameters: ModuleParameters,
    /// The test cases, in run order.
    pub executes: Vec<Execute>,
}

/// What the runner reports of one test case it ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseResult {
    /// The test case's name.
    pub test_case: String,
    /// Its verdict and log.
    pub result: TestCaseResult,
}

/// An override of a module parameter the suite does not declare: the caller's
/// mistake, not a verdict of any test case, so no case is run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverrideRefusal(String);

impl OverrideRefusal {
    /// Refuse, saying why: a value given a module parameter that the suite does
    /// not declare, or that is no value of its declared type.
    pub fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }

    /// Why.
    pub fn reason(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for OverrideRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OverrideRefusal {}

impl CaseResult {
    /// The test log of this run of the test case in the suite `suite`, in its
    /// one canonical text ([`TestCaseResult::canonical_log`]).
    pub fn canonical_log(&self, suite: &str) -> String {
        self.result.canonical_log(suite, &self.test_case)
    }
}

/// P13: the test case cannot start, so it ends at once with `error`. No
/// component was created, so the test log holds its start and its end alone.
fn refused(test_case: &str, why: String) -> CaseResult {
    let at = |event: TestLogEvent| TestLogRecord { at: 0, event };
    CaseResult {
        test_case: test_case.to_string(),
        result: TestCaseResult {
            verdict: Verdict::Error,
            ended_at: 0,
            log: vec![LogRecord {
                at: 0,
                component: MTC_NAME.to_string(),
                kind: LogKind::Error,
                detail: why,
            }],
            records: vec![
                at(TestLogEvent::TestCaseStarted),
                at(TestLogEvent::TestCaseEnded {
                    verdict: Verdict::Error,
                }),
            ],
        },
    }
}

/// Runs the test cases of `suite` that `world` selects (P11).
///
/// One at a time, on the calling thread, in the suite's order, each a fresh run
/// from `NOW = 0` with fresh entities against the adapter `adapters` builds
/// for it, given the test case's name, so that no case sees another's trace.
/// Each component reads the suite's module parameters, with the values
/// `overrides` gives in place of their defaults.
///
/// A test case whose components read a module parameter the run has no value
/// for ends with `error` (P13) before any component is created, as does one
/// for which `adapters` builds no adapter. An override of a module parameter
/// the suite does not declare is refused before any case runs.
pub fn run_suite(
    suite: &Suite,
    world: &Features,
    mut adapters: impl FnMut(&str) -> Option<Box<dyn SystemAdapter>>,
    overrides: &ModuleParameters,
) -> Result<Vec<CaseResult>, OverrideRefusal> {
    let ran = run_selected(suite, world, overrides, |test_case| {
        adapters(&test_case.name)
            .map(|adapter| (adapter, ()))
            .ok_or_else(|| "no system adapter is given for the test case".to_string())
    })?;
    Ok(ran.into_iter().map(|(result, _)| result).collect())
}

/// Runs the test cases of `suite` that `world` selects, each against its
/// recorded input trace (docs/SCE_TTCN3_LANE.md §10.5): [`run_suite`], with
/// the adapter of each test case a [`TraceAdapter`] that plays the trace
/// `traces` gives for its name, read by the test case's configuration
/// ([`TestCase::inputs`]).
///
/// A test case whose trace is not given, is of another suite or test case, or
/// does not fit its configuration (a port that is no system port of it, a type
/// its port does not take, a value that does not belong to its type) ends with
/// `error` (P13) before any component is created, its log line naming why.
/// So does one whose components read a module parameter the run has no value
/// for, as under [`run_suite`], before its trace is asked for.
pub fn run_suite_with_traces(
    suite: &Suite,
    world: &Features,
    mut traces: impl FnMut(&str) -> Result<Trace, TraceRefusal>,
    overrides: &ModuleParameters,
) -> Result<Vec<CaseResult>, OverrideRefusal> {
    let ran = run_selected(suite, world, overrides, |test_case| {
        let player = played(suite, test_case, &mut traces)?;
        Ok((Box::new(player) as Box<dyn SystemAdapter>, ()))
    })?;
    Ok(ran.into_iter().map(|(result, _)| result).collect())
}

/// What the runner reports of one test case it ran with a recorder
/// (docs/adr/0102, section 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedCase {
    /// The test case's name, verdict and log.
    pub case: CaseResult,
    /// What crossed its system adapter, as a trace of the test case, `inputs`
    /// and `outputs`; none for a test case that ended before its adapter was
    /// built, across which nothing crossed.
    pub record: Option<Trace>,
}

/// [`run_suite_with_traces`], with the player of each test case's trace
/// wrapped in a [`RecordingAdapter`] (docs/adr/0102, section 3), which
/// records what crosses it as the trace the runner's `--record-dir` writes
/// (docs/SCE_TTCN3_LANE.md §4): replayed, a record is the run it records.
pub fn record_suite_with_traces(
    suite: &Suite,
    world: &Features,
    mut traces: impl FnMut(&str) -> Result<Trace, TraceRefusal>,
    overrides: &ModuleParameters,
) -> Result<Vec<RecordedCase>, OverrideRefusal> {
    let ran = run_selected(suite, world, overrides, |test_case| {
        let player = played(suite, test_case, &mut traces)?;
        let recorder = RecordingAdapter::wrapping(Box::new(player), test_case.codecs);
        let record = recorder.record();
        Ok((Box::new(recorder) as Box<dyn SystemAdapter>, record))
    })?;
    Ok(ran
        .into_iter()
        .map(|(case, record)| {
            let record = record.map(|record| {
                record
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .trace(&suite.name, &case.test_case)
            });
            RecordedCase { case, record }
        })
        .collect())
}

/// The player of the trace `traces` gives for `test_case` of `suite`, or why
/// there is none: the trace is not given, is of another suite or test case,
/// or does not fit the test case's configuration.
fn played(
    suite: &Suite,
    test_case: &TestCase,
    traces: &mut impl FnMut(&str) -> Result<Trace, TraceRefusal>,
) -> Result<TraceAdapter, String> {
    let refused = |refusal: TraceRefusal| format!("the trace is refused: {refusal}");
    let trace = traces(&test_case.name).map_err(refused)?;
    if trace.suite != suite.name || trace.test_case != test_case.name {
        return Err(format!(
            "the trace is of the test case '{}' of the suite '{}'",
            trace.test_case, trace.suite
        ));
    }
    TraceAdapter::replaying(&trace, test_case.inputs).map_err(refused)
}

/// The adapter of a test case, with what its builder keeps of it, or why it
/// has none.
type Adapted<S> = Result<(Box<dyn SystemAdapter>, S), String>;

/// The runner of [`run_suite`], [`run_suite_with_traces`] and
/// [`record_suite_with_traces`]: the test cases `world` selects, each against
/// the adapter `adapter_of` builds for it, with what the builder keeps of it,
/// or ended with `error` for the reason it gives where it builds none.
fn run_selected<S>(
    suite: &Suite,
    world: &Features,
    overrides: &ModuleParameters,
    mut adapter_of: impl FnMut(&TestCase) -> Adapted<S>,
) -> Result<Vec<(CaseResult, Option<S>)>, OverrideRefusal> {
    let mut parameters = suite.module_parameters.clone();
    for (id, value) in overrides.values() {
        if !parameters.has(id) {
            return Err(OverrideRefusal(format!(
                "overrides the module parameter '{id}', which the suite '{}' does not declare",
                suite.name
            )));
        }
        parameters.set(id.clone(), value.clone());
    }
    let mut results = Vec::new();
    for execute in &suite.executes {
        if execute.selection.is_some_and(|selects| !selects(world)) {
            continue;
        }
        let test_case = &execute.test_case;
        if let Some(missing) = test_case
            .module_parameters
            .iter()
            .find(|id| !parameters.has(id))
        {
            results.push((
                refused(
                    &test_case.name,
                    format!(
                        "the test case reads the module parameter '{missing}', which is given no value"
                    ),
                ),
                None,
            ));
            continue;
        }
        let (adapter, kept) = match adapter_of(test_case) {
            Ok(adapted) => adapted,
            Err(why) => {
                results.push((refused(&test_case.name, why), None));
                continue;
            }
        };
        let run = TestCaseRun::new(
            test_case.configuration.clone(),
            Arc::clone(&test_case.machines),
            adapter,
            execute.guard,
            parameters.clone(),
        )
        .with_codecs(test_case.codecs);
        let result = CaseResult {
            test_case: test_case.name.clone(),
            result: run.run(),
        };
        results.push((result, Some(kept)));
    }
    Ok(results)
}
