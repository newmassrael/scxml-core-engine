// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A test suite generated in Rust (docs/SCE_TEST_PROFILE.md §11.6 to §11.8,
// §12.2, §12.6 slice 6), run end to end by the profile's runner,
// `sce_rust_runtime::test::run_suite`. The suite, its test cases and their
// configurations are the tables sce-codegen writes from the fixtures under
// `sce-build/tests/fixtures/test_profile/runtime/` into
// the module `static_datamodel` (the build script of `sce-rust-scenarios`, tree
// `rust-static-datamodel`), and the components are the
// machines it writes from the components there. Only the system adapter, which
// plays the system under test, is written here.
//
// Each case is the twin of the C++ gtest of the same name in
// `tests/integration/ATestSuiteRunsEndToEndTest.cpp`
// (`ATestSuite.RunsEveryTestCaseOfAWorldWithTheVerdictItExpects` is
// `runs_every_test_case_of_a_world_with_the_verdict_it_expects`), with the
// same suite, world, verdicts and `NOW`. One has another end here: a value that
// is none of its module parameter's type is refused before any test case runs
// (docs/adr/0247, D4), where every other runtime ends the test case that reads
// it in error.

use std::sync::{Arc, Mutex};

use sce_rust_runtime::test::{
    canonical, run_suite, run_suite_with_traces, CaseResult, Clock, Crossing, Duration, Features,
    GivenValues, Instant, LogKind, Message, Misfit, Refusal, SystemAdapter, TestBed,
    TestCaseResult, TestSystemFailure, Trace, ValueMisfit, Verdict,
};
use sce_rust_scenarios::integration::static_datamodel::{
    answers_the_job, asking_configuration, job_reply, job_request, reply_ok, runtime_suite,
};

type Request = job_request::JobRequestPayload;
type Reply = job_reply::JobReplyPayload;

const MILLISECOND: Duration = 1000;
const SECOND: Duration = 1000 * MILLISECOND;

/// How long the system under test takes to answer a request.
const ANSWER_DELAY: Duration = 500;

/// The jobs the system under test was asked for, across the test cases of a
/// run, which the test keeps while each run owns its adapter.
type Requested = Arc<Mutex<Vec<u32>>>;

/// The system under test on the system port `sut`: it answers each request,
/// ANSWER_DELAY after it, with a reply of `code` for the job the request
/// names, and records each job it was asked for.
struct Responder {
    code: u32,
    requested: Requested,
    pending: Vec<(Instant, Message)>,
}

impl SystemAdapter for Responder {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        Ok(Clock::Virtual)
    }

    fn send(
        &mut self,
        system_port: &str,
        crossing: &Crossing,
        now: Instant,
    ) -> Result<(), TestSystemFailure> {
        assert_eq!(system_port, "sut");
        let Crossing::Value(message) = crossing else {
            panic!("no codec type crosses the port sut: {crossing:?}");
        };
        let request = message
            .value_as::<Request>()
            .expect("a request travels as its record's value");
        self.requested
            .lock()
            .expect("the record of requests")
            .push(request.job);
        let reply = Reply {
            job: request.job,
            code: self.code,
        };
        // The reply's canonical form in the test log is the one the unit of a
        // template over its record writes.
        self.pending.push((
            now + ANSWER_DELAY,
            Message::new(
                job_reply::EVENT_NAME,
                reply,
                reply_ok::TYPE,
                reply_ok::canonical,
            ),
        ));
        Ok(())
    }

    fn next_input(
        &mut self,
        _until: Option<Instant>,
    ) -> Result<Option<Instant>, TestSystemFailure> {
        Ok(self.pending.first().map(|(at, _)| *at))
    }

    fn take_inputs_due(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        let due = self.pending.iter().take_while(|(at, _)| *at <= now).count();
        Ok(self
            .pending
            .drain(..due)
            .map(|(_, message)| ("sut".to_string(), Crossing::Value(message)))
            .collect())
    }

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
        Ok(())
    }
}

/// A fresh Responder for each test case, answering with `code`.
fn responders(
    code: u32,
    requested: &Requested,
) -> impl FnMut(&TestBed) -> Result<Box<dyn SystemAdapter>, TestSystemFailure> + '_ {
    move |_: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
        Ok(Box::new(Responder {
            code,
            requested: Arc::clone(requested),
            pending: Vec::new(),
        }))
    }
}

/// A world that enables `features`.
fn world(features: &[&str]) -> Features {
    features.iter().map(|feature| feature.to_string()).collect()
}

/// The suite's run in `world`, answered with `code`, with the values `given`
/// holds in place of the defaults of the module parameters it gives them.
fn run(
    world_features: &[&str],
    code: u32,
    requested: &Requested,
    given: &GivenValues,
) -> Vec<CaseResult> {
    run_suite(
        &runtime_suite::suite(),
        &world(world_features),
        responders(code, requested),
        given,
    )
    .expect("the world and the values fit the suite")
}

fn names(results: &[CaseResult]) -> Vec<&str> {
    results
        .iter()
        .map(|result| result.test_case.as_str())
        .collect()
}

/// The result of `case`, whose test case ended.
fn ended(case: &CaseResult) -> &TestCaseResult {
    case.end
        .result()
        .unwrap_or_else(|| panic!("the test case did not end: {:?}", case.end))
}

fn logged(case: &CaseResult, kind: LogKind) -> bool {
    ended(case).log.iter().any(|record| record.kind == kind)
}

fn requested_jobs(requested: &Requested) -> Vec<u32> {
    requested.lock().expect("the record of requests").clone()
}

/// P11, P12, P13, P14: in a world with every feature the suite runs every test
/// case in its order, and each ends with the verdict it expects: a job answered
/// in time passes, a PTC served passes, a removed PTC's inconclusive outweighs
/// its MTC's pass, and a guard shorter than the answer ends in error.
#[test]
fn runs_every_test_case_of_a_world_with_the_verdict_it_expects() {
    let requested = Requested::default();
    let results = run(
        &["ptcs", "removal", "guard"],
        0,
        &requested,
        &GivenValues::default(),
    );
    assert_eq!(
        names(&results),
        [
            "answers_the_job",
            "serves_a_ptc",
            "keeps_a_ptc",
            "answers_before_the_guard"
        ]
    );
    let outcome = |i: usize| ended(&results[i]);
    assert_eq!(outcome(0).verdict, Verdict::Pass, "{:?}", outcome(0).log);
    assert_eq!(
        outcome(0).ended_at,
        ANSWER_DELAY,
        "the reply is taken in the round it arrives in"
    );
    assert_eq!(outcome(1).verdict, Verdict::Pass, "{:?}", outcome(1).log);
    assert_eq!(
        outcome(1).ended_at,
        0,
        "a branch fired in every round, so time never moved"
    );
    assert_eq!(
        outcome(2).verdict,
        Verdict::Inconclusive,
        "{:?}",
        outcome(2).log
    );
    assert_eq!(outcome(2).ended_at, 15 * MILLISECOND);
    assert_eq!(outcome(3).verdict, Verdict::Error, "{:?}", outcome(3).log);
    assert_eq!(
        outcome(3).ended_at,
        100,
        "the guard, 0.1ms, ends the case before the answer"
    );
    assert!(logged(&results[3], LogKind::Error));
    assert_eq!(
        requested_jobs(&requested),
        [7, 7],
        "each asking case asks for the job the suite's module parameter gives"
    );
}

/// P2, P7: a system under test that answers with a failure code fails the
/// test case when its timer runs out. A world with no feature runs only the
/// test case no selection guards.
#[test]
fn fails_a_job_the_system_under_test_answers_with_a_failure() {
    let requested = Requested::default();
    let results = run(&[], 3, &requested, &GivenValues::default());
    assert_eq!(names(&results), ["answers_the_job"]);
    assert_eq!(ended(&results[0]).verdict, Verdict::Fail);
    assert_eq!(
        ended(&results[0]).ended_at,
        SECOND,
        "time advances to the timer's instant"
    );
    assert!(logged(&results[0], LogKind::Timeout));
}

/// The test log every runtime writes of `answers_the_job` in a world with no
/// feature, answered with success: one file the Rust and the C++ runs are both
/// held to (`ATestSuite.AGeneratedTestCaseWritesItsTestLog` in
/// `tests/integration/ATestSuiteRunsEndToEndTest.cpp`), so the agreement of
/// the backends is one set of bytes. The file ends in a newline, which no
/// canonical text holds.
const ANSWERS_THE_JOB_LOG: &str = include_str!(
    "../../../../sce-build/tests/fixtures/test_profile/runtime/expected_logs/answers_the_job.json"
);

/// docs/SCE_TEST_PROFILE.md §12.5: the test log of a generated test case, in
/// its one canonical text. The request the component sends carries the value
/// its template's unit writes, the job of the suite's module parameter; the
/// reply arrives at 500 and is taken in that round, which stops the timer,
/// passes and ends the MTC.
#[test]
fn a_generated_test_case_writes_its_test_log() {
    let requested = Requested::default();
    let results = run(&[], 0, &requested, &GivenValues::default());
    assert_eq!(names(&results), ["answers_the_job"]);
    assert_eq!(
        ended(&results[0]).canonical_log("runtime_suite", "answers_the_job"),
        ANSWERS_THE_JOB_LOG
            .strip_suffix('\n')
            .expect("the shared log ends in one newline")
    );
}

/// The recorded input trace of `answers_the_job` (docs/SCE_TTCN3_LANE.md §10):
/// the input the Responder above gives the case when it answers with success,
/// the reply of 0 to job 7 at 500, as a file every backend's player reads.
const ANSWERS_THE_JOB_TRACE: &str = include_str!(
    "../../../../sce-build/tests/fixtures/test_profile/runtime/traces/answers_the_job.json"
);

/// The directory of the suite's committed fixtures of a run.
fn runtime_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../sce-build/tests/fixtures/test_profile/runtime")
}

/// The directory of the suite's committed traces, `<test case>.json` each.
fn traces_dir() -> std::path::PathBuf {
    runtime_dir().join("traces")
}

/// The directory of the expected log of each committed trace, `<test
/// case>.json` each: the canonical log a reviewed run wrote of it, with one
/// newline after it.
fn expected_logs_dir() -> std::path::PathBuf {
    runtime_dir().join("expected_logs")
}

/// The directory of the expected record of each committed trace, `<test
/// case>.json` each: the canonical trace a reviewed run's recorder wrote of
/// it (docs/adr/0102, section 3), with one newline after it.
fn expected_records_dir() -> std::path::PathBuf {
    runtime_dir().join("expected_records")
}

/// The world that selects every test case of the suite, so that the runner
/// replays every trace of the directory.
const EVERY_FEATURE: &str = "ptcs,removal,guard";

/// The name of every file in `dir`, sorted.
fn file_names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("the directory {} is read: {e}", dir.display()))
        .map(|entry| {
            entry
                .expect("an entry of the directory is read")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// docs/SCE_TTCN3_LANE.md §12, §13.1 S2: every log the runner wrote into
/// `logs`, `<case>.log.json`, is the expected log of its case byte for byte,
/// and the runner wrote a log for every expected log and nothing else.
fn assert_every_log_is_its_expected_log(logs: &std::path::Path) {
    let expected: Vec<String> = file_names(&expected_logs_dir())
        .iter()
        .map(|name| {
            name.strip_suffix(".json")
                .unwrap_or_else(|| panic!("the expected log {name} is a .json file"))
                .to_string()
        })
        .collect();
    let written = file_names(logs);
    for name in &written {
        let case = name
            .strip_suffix(".log.json")
            .unwrap_or_else(|| panic!("the runner wrote {name}, which is no log of a case"));
        let path = expected_logs_dir().join(format!("{case}.json"));
        let want = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "the case {case} has no expected log {}: {e}",
                path.display()
            )
        });
        let log = std::fs::read_to_string(logs.join(name)).expect("the written log is read");
        assert_eq!(
            log,
            want.strip_suffix('\n')
                .unwrap_or_else(|| panic!("the expected log of {case} ends in one newline")),
            "the log of {case} is not its expected log"
        );
    }
    let written: Vec<String> = written
        .iter()
        .map(|name| name.trim_end_matches(".log.json").to_string())
        .collect();
    assert_eq!(
        written, expected,
        "the runner wrote a log of each case that has an expected log, and of no other"
    );
}

/// docs/adr/0102, C-8: every record the runner wrote into `records`,
/// `<case>.json`, is the expected record of its case byte for byte, and the
/// runner wrote a record for every expected record and nothing else.
fn assert_every_record_is_its_expected_record(records: &std::path::Path) {
    let expected = file_names(&expected_records_dir());
    let written = file_names(records);
    for name in &written {
        let path = expected_records_dir().join(name);
        let want = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "the record {name} has no expected record {}: {e}",
                path.display()
            )
        });
        let record = std::fs::read_to_string(records.join(name)).expect("the record is read");
        assert_eq!(
            record,
            want.strip_suffix('\n')
                .unwrap_or_else(|| panic!("the expected record {name} ends in one newline")),
            "the record {name} is not its expected record"
        );
    }
    assert_eq!(
        written, expected,
        "the runner wrote a record of each case that has an expected record, and of no other"
    );
}

/// docs/SCE_TTCN3_LANE.md §10.5: the generated suite replayed from the
/// committed trace of `answers_the_job` writes the test log every runtime
/// writes of it, byte for byte: the configuration's unit reads the reply from
/// its canonical form and writes it back the same, and the clock advances to
/// the trace's instant as it did to the Responder's.
#[test]
fn a_recorded_trace_replays_to_the_test_log_every_runtime_writes() {
    let results = run_suite_with_traces(
        &runtime_suite::suite(),
        &world(&[]),
        |_: &str| Trace::parse(ANSWERS_THE_JOB_TRACE),
        &GivenValues::default(),
    )
    .expect("the world and the values fit the suite");
    assert_eq!(names(&results), ["answers_the_job"]);
    assert_eq!(ended(&results[0]).verdict, Verdict::Pass);
    assert_eq!(
        ended(&results[0]).canonical_log("runtime_suite", "answers_the_job"),
        ANSWERS_THE_JOB_LOG
            .strip_suffix('\n')
            .expect("the shared log ends in one newline")
    );
}

/// A directory of the runner's logs, made empty, which `name` keeps apart
/// from every other test's.
fn log_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sce-runtime-suite-runner-{}-{name}",
        std::process::id()
    ));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("an earlier run's logs are removed");
    }
    dir
}

/// The suite's runner program, given `args` after the directories of the
/// traces and of the logs.
fn run_program(
    traces: &std::path::Path,
    logs: &std::path::Path,
    args: &[&str],
) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_runtime_suite_runner"))
        .arg("--trace-dir")
        .arg(traces)
        .arg("--log-dir")
        .arg(logs)
        .args(args)
        .output()
        .expect("the runner program runs")
}

/// docs/SCE_TTCN3_LANE.md §4: the suite's runner program runs each test case
/// its world selects against its trace and writes `<case>.log.json`, the
/// canonical log with nothing after it, and prints each case's verdict. In the
/// world of every feature it replays every trace of the directory, and each
/// log it writes is its case's expected log (§12, §13.1 S2); given
/// `--record-dir`, each record it writes there is its case's expected record
/// (docs/adr/0102, C-8). A module parameter's value on its command line
/// replaces its default; and all of the command line that does not fit the
/// suite, of the world and of the values, is refused at once with exit status 2
/// before any case runs, a line for each.
#[test]
fn the_suites_runner_program_writes_the_log_of_each_trace() {
    let logs = log_dir("every");
    let records = log_dir("every-record");
    let record_dir = records.to_string_lossy().into_owned();
    let output = run_program(
        &traces_dir(),
        &logs,
        &["--world", EVERY_FEATURE, "--record-dir", &record_dir],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "answers_the_job pass\nserves_a_ptc pass\nkeeps_a_ptc inconc\n\
         answers_before_the_guard error\n"
    );
    assert_every_log_is_its_expected_log(&logs);
    assert_every_record_is_its_expected_record(&records);
    std::fs::remove_dir_all(&logs).expect("the logs are removed");
    std::fs::remove_dir_all(&records).expect("the records are removed");

    let logs = log_dir("overridden");
    let output = run_program(
        &traces_dir(),
        &logs,
        &["--world", "", "--module-parameter", "job=9"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let log = std::fs::read_to_string(logs.join("answers_the_job.log.json"))
        .expect("the log of the case is written");
    assert!(
        log.contains("\"kind\":\"message-sent\",\"port\":\"sut\",\"type\":\"job_request\",\"value\":{\"job\":\"9\"}"),
        "the request names the job of the value given: {log}"
    );
    std::fs::remove_dir_all(&logs).expect("the logs are removed");

    let logs = log_dir("refused");
    let output = run_program(
        &traces_dir(),
        &logs,
        &[
            "--world",
            "removal,turbo",
            "--module-parameter",
            "limit=1",
            "--module-parameter",
            "job=-1",
        ],
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "feature removal: requirement-missing: removal requires ptcs, which the world does not \
         have\n\
         feature turbo: unknown: the suite has no such feature\n\
         module-parameter job: out-of-range: a uint32 is at least 0\n\
         module-parameter limit: unknown: the suite declares no such module parameter\n"
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert!(!logs.exists(), "no case ran, so no log was written");
}

/// docs/SCE_TTCN3_LANE.md §4, docs/SCE_TEST_PROFILE.md §12.4: a test case whose
/// trace is missing and one whose trace is refused have no verdict. The runner
/// prints no line for them and writes no log, says why on the standard error,
/// runs the test cases after them all the same, and its exit status is 2. What
/// an earlier run left of them in its directories is gone; the trace that was
/// refused is not, where the records go to the directory of the traces.
#[test]
fn a_case_whose_trace_is_not_played_has_no_line_and_no_log() {
    let traces = log_dir("unplayed-traces");
    std::fs::create_dir_all(&traces).expect("the traces' directory is made");
    for name in ["answers_the_job.json", "answers_before_the_guard.json"] {
        std::fs::copy(traces_dir().join(name), traces.join(name)).expect("the trace is copied");
    }
    let refused = "{\"no\":\"trace\"}\n";
    std::fs::write(traces.join("keeps_a_ptc.json"), refused).expect("the trace is written");
    for records in [log_dir("unplayed-records"), traces.clone()] {
        let logs = log_dir("unplayed");
        for dir in [&logs, &records] {
            std::fs::create_dir_all(dir).expect("the directory is made");
        }
        let left = [
            logs.join("serves_a_ptc.log.json"),
            logs.join("keeps_a_ptc.log.json"),
            records.join("serves_a_ptc.json"),
        ];
        // In the directory of the traces a record left there is a trace.
        let left = if records == traces { &left[..2] } else { &left };
        for path in left {
            std::fs::write(path, "of an earlier run").expect("the file is written");
        }
        let record_dir = records.to_string_lossy().into_owned();
        let output = run_program(
            &traces,
            &logs,
            &["--world", EVERY_FEATURE, "--record-dir", &record_dir],
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{stderr}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "answers_the_job pass\nanswers_before_the_guard error\n"
        );
        for case in ["serves_a_ptc", "keeps_a_ptc"] {
            let why = format!("{case}: trace-unfit: the trace is refused: ");
            assert_eq!(
                stderr.lines().filter(|line| line.starts_with(&why)).count(),
                1,
                "{stderr}"
            );
        }
        assert_eq!(
            file_names(&logs),
            [
                "answers_before_the_guard.log.json",
                "answers_the_job.log.json"
            ]
        );
        if records == traces {
            let kept = std::fs::read_to_string(traces.join("keeps_a_ptc.json"));
            assert_eq!(kept.expect("the trace is still there"), refused);
        } else {
            assert_eq!(
                file_names(&records),
                ["answers_before_the_guard.json", "answers_the_job.json"]
            );
            std::fs::remove_dir_all(&records).expect("the records are removed");
        }
        std::fs::remove_dir_all(&logs).expect("the logs are removed");
    }
    std::fs::remove_dir_all(&traces).expect("the traces are removed");
}

/// §11.8: a world runs the test cases whose selection it satisfies, in the
/// suite's order: `ptcs` alone selects the served PTC and not the removed one,
/// and `guard` selects the guarded case.
#[test]
fn runs_the_test_cases_a_world_selects() {
    let requested = Requested::default();
    let none = GivenValues::default();
    assert_eq!(
        names(&run(&["ptcs"], 0, &requested, &none)),
        ["answers_the_job", "serves_a_ptc"]
    );
    assert_eq!(
        names(&run(&["guard"], 0, &requested, &none)),
        ["answers_the_job", "answers_before_the_guard"]
    );
}

/// -1 §8.2.1, §11.5: a value the caller gives the module parameter replaces the
/// suite's default, and the component asks for the job it names.
#[test]
fn asks_for_the_job_an_override_of_its_module_parameter_names() {
    let requested = Requested::default();
    let mut nine = GivenValues::default();
    nine.give("job", canonical::integer(9_u32));
    let results = run(&[], 0, &requested, &nine);
    assert_eq!(results.len(), 1);
    assert_eq!(
        ended(&results[0]).verdict,
        Verdict::Pass,
        "{:?}",
        ended(&results[0]).log
    );
    assert_eq!(requested_jobs(&requested), [9]);
}

/// §12.4, docs/adr/0247, D4: a value of the module parameter that is not of its
/// type is refused by the parameter's name before any test case runs. The twin
/// of `EndsInErrorWhenAModuleParameterIsNotOfItsType`, whose runtime ends the
/// test case in error.
#[test]
fn refuses_a_module_parameter_that_is_not_of_its_type() {
    let requested = Requested::default();
    let mut given = GivenValues::default();
    given.give("job", canonical::text("seven"));
    let refusals = run_suite(
        &runtime_suite::suite(),
        &world(&[]),
        responders(0, &requested),
        &given,
    )
    .expect_err("the text is no uint32");
    assert_eq!(
        refusals.all(),
        [Refusal {
            name: "job".to_string(),
            misfit: Misfit::ModuleParameter(ValueMisfit::WrongForm),
            detail: "a uint32 is the text of its decimal digits".to_string(),
        }]
    );
    assert!(
        requested_jobs(&requested).is_empty(),
        "no component started, so none sent"
    );
}

/// §11.6, §11.7: the configuration's tables name the module parameters its
/// components read, which a suite that runs it must give, and the test case
/// names itself and its configuration.
#[test]
fn reads_the_module_parameters_its_configuration_names() {
    assert_eq!(asking_configuration::module_parameters(), ["job"]);
    assert_eq!(
        asking_configuration::configuration().mtc_type,
        "param_asker"
    );
    assert!(asking_configuration::machine("nobody").is_none());
    assert!(asking_configuration::machine("param_asker").is_some());
    let case = answers_the_job::test_case();
    assert_eq!(case.name, answers_the_job::NAME);
    assert_eq!(case.configuration, asking_configuration::configuration());
    assert_eq!(case.module_parameters, ["job"]);
}
