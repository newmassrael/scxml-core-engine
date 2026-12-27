// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the example of a test manager (`examples/test_manager`), which takes no crate
//! of SCE, does with the programs of generated suites (docs/adr/0247, order steps 4 and
//! 5), whatever language they are of: the suites' own, over their recorded traces, and
//! the one whose system adapter does what a live link, a fault or a child does to a run.
//!
//! The test of a backend names the programs it built and holds nothing else, so what is
//! asked of them is written here once. Those of Rust are
//! `backends/rust/suite-runners/tests/the_example_of_a_manager_runs_a_suites_program.rs`'s;
//! those of C++ are given to the program of this package by the ctest
//! `the_example_of_a_manager_runs_the_programs_of_the_suites` (`run.cmake`).
//!
//! On a system that is no POSIX one a program refuses a test manager (D11), so there is
//! nothing here to ask of it.

use std::collections::BTreeSet;
use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::panic::catch_unwind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Map, Value};
use tempfile::TempDir;

use test_manager::campaign::{Campaign, Needed};
use test_manager::documents::{LOG, TRACE};
use test_manager::process::Patience;
use test_manager::reader::{Failure, Outcome, NO_END_FRAME};
use test_manager::report::Report;

/// The programs one backend built.
pub struct Programs {
    /// That of `runtime_suite`, which has no system adapter.
    pub runtime_suite: PathBuf,
    /// That of `bench_suite`, which has none either.
    pub bench_suite: PathBuf,
    /// The one whose system adapter does what the variable `SCE_SCRIPTED_ADAPTER`
    /// names. `backends/rust/suite-runners/src/bin/scripted_adapter_runner.rs` says what
    /// each script is.
    pub scripted: PathBuf,
}

/// One thing the example does with the programs. It panics where they do not have it.
type Check = fn(&Programs);

/// Each of them, by its name.
const CHECKS: [(&str, Check); 6] = [
    (
        "a_campaign_over_recorded_traces_keeps_what_the_corpus_holds",
        a_campaign_over_recorded_traces_keeps_what_the_corpus_holds,
    ),
    (
        "a_run_past_its_time_is_stopped",
        a_run_past_its_time_is_stopped,
    ),
    (
        "an_adapter_that_does_not_come_back_is_killed",
        an_adapter_that_does_not_come_back_is_killed,
    ),
    (
        "a_test_case_that_crashes_leaves_its_link_to_the_next",
        a_test_case_that_crashes_leaves_its_link_to_the_next,
    ),
    (
        "a_person_is_asked_for_the_values_a_suite_needs",
        a_person_is_asked_for_the_values_a_suite_needs,
    ),
    (
        "a_campaign_that_cannot_be_run_runs_nothing",
        a_campaign_that_cannot_be_run_runs_nothing,
    ),
];

/// Does each of them with `programs`, prints a line for each, and answers the names of
/// those the programs do not have. Why one is not had is on the standard error, as the
/// words of a panic.
pub fn not_held(programs: &Programs) -> Vec<&'static str> {
    let mut not_held = Vec::new();
    for (name, check) in CHECKS {
        let held = catch_unwind(|| check(programs)).is_ok();
        println!("{} {name}", if held { "held    " } else { "NOT HELD" });
        if !held {
            not_held.push(name);
        }
    }
    not_held
}

/// How long a check waits before it says that a program hangs.
const PATIENT: Patience = Patience {
    answer: Duration::from_secs(120),
    run: None,
    grace: Duration::from_secs(120),
};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../sce-build/tests/fixtures/test_profile/runtime")
}

/// A campaign over all the test cases that need no feature, of the program
/// `program` makes, which writes to `directory`.
fn campaign<'c>(program: &'c dyn Fn() -> Command, directory: &TempDir) -> Campaign<'c> {
    Campaign {
        program,
        world: Vec::new(),
        test_cases: Vec::new(),
        values: Map::new(),
        traces: None,
        directory: directory.path().to_path_buf(),
        patience: PATIENT,
    }
}

/// For a campaign that has every value it needs.
fn nobody_is_asked(needed: &Needed) -> io::Result<String> {
    panic!("nothing needs a value: {needed:?}")
}

/// The report of `campaign`, which has every value it needs.
fn report(campaign: Campaign) -> Report {
    let report = campaign.run(&mut nobody_is_asked);
    report.expect("the manager can write its files")
}

/// The failure that is the one end of `report`.
fn failure(report: &Report) -> &Failure {
    match report.rows.as_slice() {
        [row] => match &row.conclusion.outcome {
            Outcome::Failed(failure) => failure,
            other => panic!("it is no failure: {other:?}"),
        },
        rows => panic!("one test case is run: {rows:?}"),
    }
}

/// What the campaign in `directory` kept of the test case `test_case`.
fn kept(directory: &TempDir, test_case: &str, file: &str) -> Option<String> {
    let test_case = directory.path().join("test_cases").join(test_case);
    std::fs::read_to_string(test_case.join(file)).ok()
}

/// Every test case of a suite, each in a process of its own and over its recorded
/// trace, has the verdict, the test log and the record the corpus holds of it, byte
/// for byte. The records, which are traces, replay to the same.
fn a_campaign_over_recorded_traces_keeps_what_the_corpus_holds(programs: &Programs) {
    let program = || Command::new(&programs.runtime_suite);
    let directory = tempfile::tempdir().expect("a directory");
    let traces = corpus().join("traces");
    let recorded: BTreeSet<String> = std::fs::read_dir(&traces)
        .expect("the corpus has traces")
        .map(|entry| {
            let path = entry.expect("an entry").path();
            let test_case = path.file_stem().expect("a name");
            test_case.to_string_lossy().into_owned()
        })
        .collect();
    let report = report(Campaign {
        world: ["ptcs", "removal", "guard"].map(str::to_string).to_vec(),
        traces: Some(traces),
        ..campaign(&program, &directory)
    });
    let run: BTreeSet<String> = report
        .rows
        .iter()
        .map(|row| row.test_case.clone())
        .collect();
    assert_eq!(run, recorded, "{report}");
    for row in &report.rows {
        let test_case = row.test_case.as_str();
        let expected = |kind: &str| {
            let path = corpus().join(kind).join(format!("{test_case}.json"));
            let text = std::fs::read_to_string(&path);
            let text = text.unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            text.trim_end_matches('\n').to_string()
        };
        let log = expected("expected_logs");
        assert_eq!(kept(&directory, test_case, LOG).as_ref(), Some(&log));
        let record = expected("expected_records");
        assert_eq!(kept(&directory, test_case, TRACE), Some(record));
        let log: Value = serde_json::from_str(&log).expect("a log is JSON");
        let Outcome::Verdict { verdict, .. } = &row.conclusion.outcome else {
            panic!("{test_case}: {:?}", row.conclusion);
        };
        assert_eq!(log["verdict"], verdict.as_str(), "{test_case}");
    }
}

/// A run that takes longer than it may is stopped, which is neither a verdict nor a
/// failure of the test system; what crossed until then is kept, and no log is.
fn a_run_past_its_time_is_stopped(programs: &Programs) {
    let program = scripted(programs, "outlives_its_manager");
    let directory = tempfile::tempdir().expect("a directory");
    let report = report(Campaign {
        patience: Patience {
            run: Some(Duration::from_secs(1)),
            ..PATIENT
        },
        ..campaign(&program, &directory)
    });
    let [row] = report.rows.as_slice() else {
        panic!("one test case is run: {report}");
    };
    let stopped = Outcome::Stopped {
        by: "request".to_string(),
    };
    assert_eq!(row.conclusion.outcome, stopped, "{report}");
    assert!(!report.passed());
    let trace = kept(&directory, "answers_the_job", TRACE).expect("the run had started");
    let trace: Value = serde_json::from_str(&trace).expect("a trace is JSON");
    assert_eq!(trace["outputs"][0]["type"], "job_request");
    assert_eq!(kept(&directory, "answers_the_job", LOG), None);
}

/// A program whose adapter does not come back is killed once the grace is over, and
/// what it had said by then is no verdict.
fn an_adapter_that_does_not_come_back_is_killed(programs: &Programs) {
    let program = scripted(programs, "does_not_hear_its_stop");
    let directory = tempfile::tempdir().expect("a directory");
    let report = report(Campaign {
        patience: Patience {
            run: Some(Duration::from_secs(1)),
            grace: Duration::from_secs(2),
            ..PATIENT
        },
        ..campaign(&program, &directory)
    });
    assert_eq!(failure(&report).name, NO_END_FRAME, "{report}");
    assert!(!report.passed());
    assert!(kept(&directory, "answers_the_job", TRACE).is_some());
    assert_eq!(kept(&directory, "answers_the_job", LOG), None);
}

/// A test case that crashes and leaves a child on the test link takes nothing from
/// the next one, which opens the same link and passes (docs/adr/0247, D13). While
/// the child had it, the link could not be opened.
///
/// The link is a port this check was given and lets go of, so for a moment it is
/// nobody's, and another process of the machine may be given it. The run that opens
/// it then ends with `test-link-unavailable`, and the manager is not at fault.
fn a_test_case_that_crashes_leaves_its_link_to_the_next(programs: &Programs) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
    let link = listener.local_addr().expect("a bound address").to_string();
    let on_the_link = |script: &'static str| {
        let link = link.clone();
        move || {
            let mut command = scripted(programs, script)();
            command.env("SCE_SCRIPTED_LINK", &link);
            command
        }
    };
    let opens = on_the_link("opens_its_link");
    let directory = tempfile::tempdir().expect("a directory");
    let taken = report(campaign(&opens, &directory));
    assert_eq!(failure(&taken).name, "test-link-unavailable", "{taken}");
    assert_eq!(failure(&taken).system_port.as_deref(), Some("sut"));
    drop(listener);

    let crashes = on_the_link("crashes_with_a_child_on_its_link");
    let directory = tempfile::tempdir().expect("a directory");
    let crashed = report(campaign(&crashes, &directory));
    assert_eq!(failure(&crashed).name, NO_END_FRAME, "{crashed}");

    let directory = tempfile::tempdir().expect("a directory");
    let next = report(campaign(&opens, &directory));
    assert!(next.passed(), "{next}");
}

/// A person is asked for what the test case and its test bed read and the suite has
/// no default for, told its form and whether it is a secret. What they answer is
/// judged before anything runs; a program with no system adapter then says that it
/// has none, which is a failure of the test system and no verdict.
fn a_person_is_asked_for_the_values_a_suite_needs(programs: &Programs) {
    let program = || Command::new(&programs.bench_suite);
    let asks = |access_key: &str| {
        let directory = tempfile::tempdir().expect("a directory");
        let mut asked = Vec::new();
        let report = campaign(&program, &directory).run(&mut |needed: &Needed| {
            asked.push((
                needed.name.to_string(),
                needed.form.clone(),
                needed.is_secret,
            ));
            Ok(match needed.name {
                "device_address" => "bench-3".to_string(),
                _ => access_key.to_string(),
            })
        });
        (report.expect("it can write its files"), asked, directory)
    };
    let (report, asked, _directory) = asks("0A0B");
    let text = |text: &str| text.to_string();
    assert_eq!(
        asked,
        [
            (
                text("device_address"),
                text("text of at most 64 bytes"),
                false
            ),
            (
                text("access_key"),
                text("at most 16 octets, in upper-case hex"),
                true
            ),
        ]
    );
    assert_eq!(failure(&report).name, "adapter-missing", "{report}");

    let (report, _, directory) = asks("a key");
    assert_eq!(refusals(&report, "check"), [json!("access_key")]);
    assert!(!directory.path().join("test_cases").exists());
}

/// A campaign that cannot be run is one of which nothing is run: a world the suite
/// does not have, a test case it does not have, and a trace that is not there,
/// which would leave the test case to the adapter of the program.
fn a_campaign_that_cannot_be_run_runs_nothing(programs: &Programs) {
    let program = || Command::new(&programs.runtime_suite);
    let directory = tempfile::tempdir().expect("a directory");
    let no_world = report(Campaign {
        world: vec!["no-such-feature".to_string()],
        ..campaign(&program, &directory)
    });
    assert_eq!(refusals(&no_world, "describe"), [json!("no-such-feature")]);
    let no_test_case = report(Campaign {
        test_cases: vec!["no_such_test_case".to_string()],
        ..campaign(&program, &directory)
    });
    assert_eq!(
        refusals(&no_test_case, "check"),
        [json!("no_such_test_case")]
    );
    let no_trace = Campaign {
        traces: Some(directory.path().to_path_buf()),
        ..campaign(&program, &directory)
    };
    let no_trace = no_trace.run(&mut nobody_is_asked);
    let error = no_trace.expect_err("the trace is not there");
    assert_eq!(error.kind(), io::ErrorKind::NotFound, "{error}");
    assert!(
        error.to_string().contains("answers_the_job.json"),
        "{error}"
    );
    assert!(!directory.path().join("test_cases").exists());
}

/// What makes the command of the program whose system adapter does what `script`
/// says.
fn scripted<'p>(programs: &'p Programs, script: &'static str) -> impl Fn() -> Command + 'p {
    move || {
        let mut command = Command::new(&programs.scripted);
        command.env("SCE_SCRIPTED_ADAPTER", script);
        command
    }
}

/// The names of what the request `asked` was refused for, of a campaign that ran
/// nothing for it.
fn refusals(report: &Report, asked: &str) -> Vec<Value> {
    assert!(report.rows.is_empty() && !report.passed(), "{report}");
    match &report.not_run {
        Some((request, conclusion)) if request == asked => match &conclusion.outcome {
            Outcome::Refused(refusals) => {
                let names = refusals.iter().map(|refusal| refusal["name"].clone());
                names.collect()
            }
            other => panic!("it is not refused: {other:?}"),
        },
        other => panic!("nothing was run for the `{asked}`: {other:?}"),
    }
}
