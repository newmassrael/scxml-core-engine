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
use std::sync::{Arc, PoisonError};

use super::crossing::Codecs;
use super::failure::{FailureClass, RunFailure, TestSystemFailure};
use super::module_parameters::{GivenValues, ModuleParameter, ModuleParameters};
use super::port::Duration;
use super::recorder::RecordingAdapter;
use super::refusal::{FeatureMisfit, Misfit, Refusal, Refusals, TestCaseMisfit, ValueMisfit};
use super::run::{Configuration, FailedRun, MachineFactory, StoppedRun, TestCaseEnd, TestCaseRun};
use super::stop::Stop;
use super::system_adapter::{SystemAdapter, TestBed, TestBedPort};
use super::system_port::SystemPort;
use super::trace::{InputReader, Trace, TraceAdapter, TraceRefusal};
use super::verdict::Verdict;

/// The features a world of a suite's feature model enables (ADR 0057 §2): a
/// configuration of the model, closed under its `requires` edges, which a run
/// is refused in where it is not ([`Suite::judged`]).
pub type Features = BTreeSet<String>;

/// A feature of the suite's feature model (docs/adr/0057, §2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feature {
    /// Its name.
    pub name: String,
    /// The features it requires directly, by name: a world that has it has each
    /// of them.
    pub requires: Vec<String>,
}

/// Whether `world` enables `feature`: the one test a selection is made of.
pub fn enabled(world: &Features, feature: &str) -> bool {
    world.contains(feature)
}

/// A `test-case` (§11.7): its name and what it runs in.
///
/// The configuration, the machines of its components and its system ports are
/// its configuration's; the module parameters are the ids every component of
/// the configuration reads, which the suite must give, as it must each a map of
/// a system port names ([`TestCase::test_bed_values`]).
#[derive(Clone)]
pub struct TestCase {
    /// The test case's name in the suite and in the test log.
    pub name: String,
    /// What it is to show, in one sentence for whoever picks it: its test
    /// purpose (docs/adr/0247, D3); none where its document says nothing.
    pub description: Option<String>,
    /// The configuration it runs.
    pub configuration: Configuration,
    /// The machines of the configuration's component types.
    pub machines: MachineFactory,
    /// The ids of the module parameters its components read.
    pub module_parameters: Vec<String>,
    /// The system ports of its configuration, in the order the document
    /// declares them, as the maker of its adapter is told of them
    /// ([`TestBed::ports`]).
    pub system_ports: Vec<SystemPort>,
    /// The reader of its configuration's inputs, which a trace replayed for it
    /// is read with ([`run_suite_with_traces`]): which records each system port
    /// takes, and each record's value from its canonical form.
    pub inputs: InputReader,
    /// The codec door of its configuration (docs/adr/0102, section 2.2): the
    /// decode and the encode of each codec type its system ports carry,
    /// [`Codecs::NONE`] where they carry none.
    pub codecs: Codecs,
}

impl TestCase {
    /// The ids of the module parameters whose values the maps of its
    /// configuration hand its system adapter (docs/adr/0247, D12), each once,
    /// by name. A component may read one of them too.
    pub fn test_bed_values(&self) -> BTreeSet<&str> {
        self.system_ports
            .iter()
            .flat_map(SystemPort::module_parameters)
            .collect()
    }

    /// The ids of the module parameters its components read, each once, by name.
    pub(super) fn component_values(&self) -> BTreeSet<&str> {
        self.module_parameters.iter().map(String::as_str).collect()
    }

    /// The ids of the module parameters a run of it needs a value of: those its
    /// components read, and then those its maps hand over.
    fn needs(&self) -> impl Iterator<Item = &str> {
        self.module_parameters
            .iter()
            .map(String::as_str)
            .chain(self.test_bed_values())
    }

    /// The system ports it maps, as the maker of its adapter is told of them,
    /// with the values of `parameters` its maps name. One no component port is
    /// mapped to is left out, which a generated configuration has none of
    /// (§11.6).
    fn test_bed_ports(&self, parameters: &ModuleParameters) -> Vec<TestBedPort> {
        self.system_ports
            .iter()
            .filter_map(|port| {
                let (component_port, _) = self
                    .configuration
                    .mappings
                    .iter()
                    .find(|(_, system_port)| *system_port == port.id)?;
                Some(TestBedPort {
                    system_port: port.id.clone(),
                    component_port: component_port.clone(),
                    inputs: port.inputs.clone(),
                    outputs: port.outputs.clone(),
                    values: port.values(parameters),
                })
            })
            .collect()
    }
}

/// A selection (§11.8): whether a world of the suite's features runs a test
/// case. A condition of ADR 0057's grammar, lowered to the features it names.
pub type Selection = fn(&Features) -> bool;

/// One `<sce:execute>` (§11.8, P11): a test case, its bounds, and its selection.
#[derive(Clone)]
pub struct Execute {
    /// The test case.
    pub test_case: TestCase,
    /// The guard: the test case's time limit, if it has one.
    pub guard: Option<Duration>,
    /// The most rounds one instant of the test case takes, if it states a
    /// bound (docs/adr/0242, D7).
    pub max_rounds: Option<u32>,
    /// The selection, or none for a test case every world runs.
    pub selection: Option<Selection>,
}

/// A `test-suite` (§11.8): the features its test cases are selected by, its
/// module parameters, and its test cases in run order; and what tells it from
/// another of its name.
#[derive(Clone, Default)]
pub struct Suite {
    /// The suite's name.
    pub name: String,
    /// The version its author gave it; none where its document gives none.
    pub version: Option<String>,
    /// The digest of the documents its unit was generated from (docs/adr/0094),
    /// in lower-case hex, which tells two suites of one version and two contents
    /// apart; none where the tables are no generator's, or the generator was
    /// given no digest.
    pub source_hash: Option<String>,
    /// The features of its feature model, in the model's order; none where it
    /// imports no model.
    pub features: Vec<Feature>,
    /// The module parameters it declares, in its document's order.
    pub module_parameters: Vec<ModuleParameter>,
    /// The test cases, in run order.
    pub executes: Vec<Execute>,
}

/// What the runner reports of one test case it ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseResult {
    /// The test case's name.
    pub test_case: String,
    /// How its run ended: with a verdict and a test log, or with neither.
    pub end: TestCaseEnd,
}

impl Execute {
    /// Whether `world` selects the test case (P11).
    pub fn is_selected(&self, world: &Features) -> bool {
        self.selection.is_none_or(|selects| selects(world))
    }

    /// What the system adapter of a run of it with `parameters`, ended from
    /// outside by `stop`, is made for.
    pub(super) fn test_bed(&self, parameters: &ModuleParameters, stop: &Stop) -> TestBed {
        TestBed {
            test_case: self.test_case.name.clone(),
            ports: self.test_case.test_bed_ports(parameters),
            stop: stop.clone(),
        }
    }

    /// The run of it with `parameters` against `adapter`.
    pub(super) fn run_against(
        &self,
        adapter: Box<dyn SystemAdapter>,
        parameters: ModuleParameters,
    ) -> TestCaseRun {
        TestCaseRun::new(
            self.test_case.configuration.clone(),
            Arc::clone(&self.test_case.machines),
            adapter,
            self.guard,
            parameters,
        )
        .with_codecs(self.test_case.codecs)
        .with_max_rounds(self.max_rounds)
    }
}

impl Suite {
    /// What of the suite `world` selects, in the suite's order (P11).
    fn selected(&self, world: &Features) -> Vec<&Execute> {
        self.executes
            .iter()
            .filter(|execute| execute.is_selected(world))
            .collect()
    }

    /// Each test case of the suite once, in the suite's order, as a run of it in
    /// `world` is made: by the first `<sce:execute>` of it the world selects,
    /// and by its first where the world selects none.
    pub(super) fn test_cases(&self, world: &Features) -> Vec<&Execute> {
        let mut listed: Vec<&Execute> = Vec::new();
        for execute in &self.executes {
            let name = &execute.test_case.name;
            match listed
                .iter_mut()
                .find(|other| other.test_case.name == *name)
            {
                Some(other) if !other.is_selected(world) && execute.is_selected(world) => {
                    *other = execute;
                }
                Some(_) => {}
                None => listed.push(execute),
            }
        }
        listed
    }

    /// The module parameters a run of the test cases `world` selects hands its
    /// components and its system adapters: what `given` gives each the suite
    /// declares, and its default where it gives none.
    ///
    /// Everything that does not fit is refused at once (docs/adr/0247, D4): a
    /// feature of the world the suite does not have or whose requirements the
    /// world does not have; a value that does not belong to the type of its
    /// parameter, whether a test case reads it or not; a value of a parameter
    /// the suite does not declare; and a parameter a selected test case reads
    /// that has neither a value nor a default. This is the judgement every
    /// runner of this module makes before its first test case, so what it
    /// takes no run of it refuses.
    pub fn judged(
        &self,
        world: &Features,
        given: &GivenValues,
    ) -> Result<ModuleParameters, Refusals> {
        self.judged_to_run(self.world_refused(world), &self.selected(world), given)
    }

    /// [`Suite::judged`], for the runs of the test cases `test_cases` names, as
    /// a test manager asks for them (docs/adr/0247, D4).
    ///
    /// Refused with the rest, after the world: a test case `world` does not
    /// select, and one the suite does not have. A module parameter that has
    /// neither a value nor a default is refused where a test case named here
    /// reads it.
    pub fn judged_for(
        &self,
        world: &Features,
        test_cases: &BTreeSet<String>,
        given: &GivenValues,
    ) -> Result<ModuleParameters, Refusals> {
        let refused = |name: &str, misfit: TestCaseMisfit, detail: &str| Refusal {
            name: name.to_string(),
            misfit: Misfit::TestCase(misfit),
            detail: detail.to_string(),
        };
        let known = self.test_cases(world);
        let named: Vec<&Execute> = known
            .iter()
            .copied()
            .filter(|execute| test_cases.contains(&execute.test_case.name))
            .collect();
        let mut refusals = self.world_refused(world);
        refusals.extend(
            named
                .iter()
                .filter(|execute| !execute.is_selected(world))
                .map(|execute| {
                    refused(
                        &execute.test_case.name,
                        TestCaseMisfit::NotSelected,
                        "the world does not select it",
                    )
                }),
        );
        refusals.extend(
            test_cases
                .iter()
                .filter(|name| !known.iter().any(|execute| execute.test_case.name == **name))
                .map(|name| {
                    refused(
                        name,
                        TestCaseMisfit::Unknown,
                        "the suite has no such test case",
                    )
                }),
        );
        self.judged_to_run(refusals, &named, given)
    }

    /// The judgement of `given` for runs of the test cases `to_run`, after
    /// `refusals`, what was refused before it.
    fn judged_to_run(
        &self,
        mut refusals: Vec<Refusal>,
        to_run: &[&Execute],
        given: &GivenValues,
    ) -> Result<ModuleParameters, Refusals> {
        let mut parameters = ModuleParameters::default();
        for parameter in &self.module_parameters {
            match parameter.value(given) {
                Ok(Some(value)) => parameters.set(parameter.id.clone(), value),
                Ok(None) => {
                    if let Some(reader) = reader_of(to_run, &parameter.id) {
                        refusals.push(unread(
                            &parameter.id,
                            ValueMisfit::Missing,
                            format!("{reader} reads it and it has no default"),
                        ));
                    }
                }
                Err(refusal) => refusals.push(refusal),
            }
        }
        for id in self.undeclared(to_run, given) {
            refusals.push(if given.has(id) {
                unread(
                    id,
                    ValueMisfit::Unknown,
                    "the suite declares no such module parameter".to_string(),
                )
            } else {
                unread(
                    id,
                    ValueMisfit::Missing,
                    "a test case reads it and the suite does not declare it".to_string(),
                )
            });
        }
        Refusals::of(refusals)?;
        Ok(parameters)
    }

    /// Refuses `world` where it is no world of the suite, everything of it that is
    /// not at once, as [`Suite::judged`] does.
    pub(super) fn judged_world(&self, world: &Features) -> Result<(), Refusals> {
        Refusals::of(self.world_refused(world))
    }

    /// What of `world` is no world of the suite: a feature whose requirements
    /// it does not have, in the suite's order, and then each the suite does not
    /// have, by name.
    fn world_refused(&self, world: &Features) -> Vec<Refusal> {
        let refused = |name: &str, misfit: FeatureMisfit, detail: String| Refusal {
            name: name.to_string(),
            misfit: Misfit::Feature(misfit),
            detail,
        };
        let open = self
            .features
            .iter()
            .filter(|feature| enabled(world, &feature.name))
            .filter_map(|feature| {
                let missing: Vec<&str> = feature
                    .requires
                    .iter()
                    .map(String::as_str)
                    .filter(|required| !enabled(world, required))
                    .collect();
                (!missing.is_empty()).then(|| {
                    refused(
                        &feature.name,
                        FeatureMisfit::RequirementMissing,
                        format!(
                            "{} requires {}, which the world does not have",
                            feature.name,
                            missing.join(" and ")
                        ),
                    )
                })
            });
        let unknown = world
            .iter()
            .filter(|name| !self.features.iter().any(|feature| feature.name == **name))
            .map(|name| {
                refused(
                    name,
                    FeatureMisfit::Unknown,
                    "the suite has no such feature".to_string(),
                )
            });
        open.chain(unknown).collect()
    }

    /// The module parameters the suite does not declare, by name, that `given`
    /// gives a value or a test case of `to_run` reads. A generated suite
    /// declares every one its test cases read, which the build has checked.
    fn undeclared<'s>(
        &'s self,
        to_run: &[&'s Execute],
        given: &'s GivenValues,
    ) -> BTreeSet<&'s str> {
        to_run
            .iter()
            .flat_map(|execute| execute.test_case.needs())
            .chain(given.names())
            .filter(|id| {
                !self
                    .module_parameters
                    .iter()
                    .any(|parameter| parameter.id == **id)
            })
            .collect()
    }
}

/// The first test case of `to_run` that reads the module parameter `id`, for a
/// component or for its system adapter, by name.
fn reader_of<'s>(to_run: &[&'s Execute], id: &str) -> Option<&'s str> {
    to_run
        .iter()
        .map(|execute| &execute.test_case)
        .find(|test_case| test_case.needs().any(|needed| needed == id))
        .map(|test_case| test_case.name.as_str())
}

/// The refusal of the module parameter `id`, of which no value was read.
fn unread(id: &str, misfit: ValueMisfit, detail: String) -> Refusal {
    Refusal {
        name: id.to_string(),
        misfit: Misfit::ModuleParameter(misfit),
        detail,
    }
}

impl CaseResult {
    /// The test log of this run of the test case in the suite `suite`, in its
    /// one canonical text ([`super::TestCaseResult::canonical_log`]); none of a
    /// run that was stopped or that the test system failed in, which has no
    /// verdict for the log to state.
    pub fn canonical_log(&self, suite: &str) -> Option<String> {
        self.end
            .result()
            .map(|result| result.canonical_log(suite, &self.test_case))
    }

    /// The verdict of the test case (P14), where its run has one.
    pub fn verdict(&self) -> Option<Verdict> {
        self.end.result().map(|result| result.verdict)
    }
}

/// Runs the test cases of `suite` that `world` selects (P11).
///
/// One at a time, on the calling thread, in the suite's order, each a fresh run
/// from `NOW = 0` with fresh entities against the adapter `adapters` makes for
/// its [`TestBed`], so that no case sees another's trace. Each component reads
/// the suite's module parameters, with the values `given` holds in place of
/// their defaults, and the test bed has those the maps of the test case hand
/// over.
///
/// Before any test case runs, everything of `world` and of `given` that does
/// not fit the suite is refused at once, a module parameter a selected test
/// case reads and that has no value among it ([`Suite::judged`]). A test case
/// for which `adapters` answers a failure has failed before it started
/// ([`TestCaseEnd::Failed`]), and the next is run all the same.
pub fn run_suite(
    suite: &Suite,
    world: &Features,
    mut adapters: impl FnMut(&TestBed) -> Result<Box<dyn SystemAdapter>, TestSystemFailure>,
    given: &GivenValues,
) -> Result<Vec<CaseResult>, Refusals> {
    let ran = run_selected(suite, world, given, |_test_case, bed| {
        Ok((adapters(bed)?, ()))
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
/// its port does not take, a value that does not belong to its type) has no
/// verdict: the test system failed before it started
/// ([`FailureClass::TraceUnfit`]), and the failure names why.
/// What does not fit of `world` and of `given` is refused as under
/// [`run_suite`], before any trace is asked for.
pub fn run_suite_with_traces(
    suite: &Suite,
    world: &Features,
    mut traces: impl FnMut(&str) -> Result<Trace, TraceRefusal>,
    given: &GivenValues,
) -> Result<Vec<CaseResult>, Refusals> {
    let ran = run_selected(suite, world, given, |test_case, _bed| {
        let player = played(suite, test_case, traces(&test_case.name))?;
        Ok((Box::new(player) as Box<dyn SystemAdapter>, ()))
    })?;
    Ok(ran.into_iter().map(|(result, _)| result).collect())
}

/// What the runner reports of one test case it ran with a recorder
/// (docs/adr/0102, section 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedCase {
    /// The test case's name and how its run ended.
    pub case: CaseResult,
    /// What crossed its system adapter, as a trace of the test case, `inputs`
    /// and `outputs`, however its run ended; none for a test case whose trace
    /// was not played, for which nothing crossed.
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
    given: &GivenValues,
) -> Result<Vec<RecordedCase>, Refusals> {
    let ran = run_selected(suite, world, given, |test_case, _bed| {
        let player = played(suite, test_case, traces(&test_case.name))?;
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

/// The player of `trace`, given for `test_case` of `suite`, or why there is
/// none: the trace is not given, is of another suite or test case, or does not
/// fit the test case's configuration.
pub(super) fn played(
    suite: &Suite,
    test_case: &TestCase,
    trace: Result<Trace, TraceRefusal>,
) -> Result<TraceAdapter, RunFailure> {
    let unfit = |detail: String| RunFailure {
        class: FailureClass::TraceUnfit,
        system_port: None,
        detail,
    };
    let refused = |refusal: TraceRefusal| unfit(format!("the trace is refused: {refusal}"));
    let trace = trace.map_err(refused)?;
    if trace.suite != suite.name || trace.test_case != test_case.name {
        return Err(unfit(format!(
            "the trace is of the test case '{}' of the suite '{}'",
            trace.test_case, trace.suite
        )));
    }
    TraceAdapter::replaying(&trace, test_case.inputs).map_err(refused)
}

/// The adapter of a test case, with what its maker keeps of it, or why there
/// is none.
type Adapted<S> = Result<(Box<dyn SystemAdapter>, S), RunFailure>;

/// The runner of [`run_suite`], [`run_suite_with_traces`] and
/// [`record_suite_with_traces`]: the test cases `world` selects, each against
/// the adapter `adapter_of` makes for its test bed, with what the maker keeps of
/// it, or failed before it started where it makes none.
fn run_selected<S>(
    suite: &Suite,
    world: &Features,
    given: &GivenValues,
    mut adapter_of: impl FnMut(&TestCase, &TestBed) -> Adapted<S>,
) -> Result<Vec<(CaseResult, Option<S>)>, Refusals> {
    let parameters = suite.judged(world, given)?;
    let mut results = Vec::new();
    for execute in suite.selected(world) {
        let test_case = &execute.test_case;
        // The run's own, which its adapter has a clone of and may raise.
        let stop = Stop::new();
        let bed = execute.test_bed(&parameters, &stop);
        let (end, kept) = match adapter_of(test_case, &bed) {
            Ok((adapter, kept)) => {
                let run = execute.run_against(adapter, parameters.clone());
                (run.run_unless_stopped(&stop), Some(kept))
            }
            // What a wait the stop ended answered is no failure, as it is none
            // of an adapter's.
            Err(_) if stop.is_stopped() => (TestCaseEnd::Stopped(StoppedRun::not_started()), None),
            Err(failure) => (TestCaseEnd::Failed(FailedRun::not_started(failure)), None),
        };
        let case = CaseResult {
            test_case: bed.test_case,
            end,
        };
        results.push((case, kept));
    }
    Ok(results)
}
