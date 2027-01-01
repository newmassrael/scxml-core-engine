// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/SCE_TTCN3_LANE.md §12, §13.1 S2: every trace of the corpus replays, through
// its suite's runner program, to its expected log, byte for byte. Each suite's
// runner is the `main` of its generated unit (§4), made a program by a target of
// one line under `src/bin/`; the suites are the ones sce-codegen writes into
// the module `static_datamodel` (the build script of `sce-rust-scenarios`, tree
// `rust-static-datamodel`). runtime_suite's own traces are
// replayed by `a_test_suite_runs_through_its_runner.rs`, beside the rest of what
// that suite is held to.
//
// The expected logs are the canonical logs a reviewed run of the Rust runner wrote
// for each trace, written by `scripts/regen_corpus_expected_logs.sh` and committed;
// the other backends are held to the same files.
//
// docs/adr/0102, C-8: the runner given `--record-dir` writes the record of each
// trace, what crossed the system adapter of the run as a trace of its own with
// its `outputs` (section 3), and each record is its expected record byte for
// byte, `expected_records/<test case>.json`, written by the same script; the
// records, replayed, are the same runs, so they write the same logs.

use std::path::{Path, PathBuf};

/// A suite of the corpus and how its runner is run over its traces.
struct Replayed {
    /// The suite's unit name, which names the directory of its runs.
    suite: &'static str,
    /// Its runner program.
    runner: &'static str,
    /// The world that selects every test case, as `--world` takes it.
    world: &'static str,
    /// What the runner prints on its standard output: each test case its world
    /// selects, in the suite's order, with its verdict.
    verdicts: &'static str,
}

/// docs/SCE_TTCN3_LANE.md §12.2: signed and 64-bit integers in a message, the
/// verdicts `fail` and `none`, the two ways to `error` a document leads a run
/// to, a test case that can never end and a dynamic error, and a branch taken
/// before the states it leaves log their exits (docs/SCE_TEST_PROFILE.md §4.4).
const BOUNDARY: Replayed = Replayed {
    suite: "boundary_suite",
    runner: env!("CARGO_BIN_EXE_boundary_suite_runner"),
    world: "",
    verdicts: "exchanges_signed_numbers pass\nanswers_another_job fail\nsets_no_verdict none\n\
               never_ends error\nsends_to_a_removed_ptc error\ntakes_before_its_exits pass\n",
};

/// docs/SCE_TEST_PROFILE.md §11.8: a status every matcher of `every_matcher`
/// accepts, at 1 ms; the helper is told and passes, and the tester settles for
/// the duration its start gives and passes at 501 ms.
const JOB: Replayed = Replayed {
    suite: "job_suite",
    runner: env!("CARGO_BIN_EXE_job_suite_runner"),
    world: "job-timeout,job-retry",
    verdicts: "completes_in_time pass\n",
};

/// docs/SCE_TEST_PROFILE.md §9.5: an order of two lines, a customer and a card,
/// which `order_placed_match` accepts over its union, its list of records and
/// its template references, at 1 ms.
const ORDERS: Replayed = Replayed {
    suite: "orders_suite",
    runner: env!("CARGO_BIN_EXE_orders_suite_runner"),
    world: "",
    verdicts: "orders_case pass\n",
};

/// docs/SCE_TEST_PROFILE.md §4.5 (P5), §4.7 (P7): an order at 100 ms, which the
/// atomic state's own targetless branch takes before its ancestor's, and one at
/// 500 ms, which the ancestor's internal branch takes, restarting the running
/// timer; the inner timer then runs out twice and the tester passes at 1250 ms.
const NESTED: Replayed = Replayed {
    suite: "nested_suite",
    runner: env!("CARGO_BIN_EXE_nested_suite_runner"),
    world: "",
    verdicts: "nested_case pass\n",
};

/// docs/SCE_TEST_PROFILE.md §11.4, §11.5: a batch whose second chunk is an
/// initiation, whose cookie the tester stores by a value redirect and sends back
/// with its octet at the index 1 replaced, passing at 2 ms; and a cookie of
/// one octet, too short for the replacement, a dynamic error of the send
/// (§5.2, P13).
const COOKIE: Replayed = Replayed {
    suite: "cookie_suite",
    runner: env!("CARGO_BIN_EXE_cookie_suite_runner"),
    world: "",
    verdicts: "echoes_the_cookie pass\nmeets_a_short_cookie error\n",
};

/// docs/SCE_TEST_PROFILE.md §4.7: timers started for durations computed from
/// the module parameters, a third of a lease of 10 s (3333333 us, the exact
/// fraction truncated once) and half as long again as it, passing at
/// 18333333 us; a division by zero and a negative duration, dynamic errors
/// (§5.2, P13).
const KEEPALIVE: Replayed = Replayed {
    suite: "keepalive_suite",
    runner: env!("CARGO_BIN_EXE_keepalive_suite_runner"),
    world: "",
    verdicts: "keeps_alive pass\ndivides_by_zero error\nmeets_a_negative_duration error\n",
};

/// docs/adr/0102, amendment of 2026-12-26: octets no codec reads, taken by a
/// receive any, as a message that reads is, and left at the head of the port by
/// a receive with a template. The suite's messages are of a codec, so its traces
/// hold octets, and it is replayed by the backends that read them for a test
/// case (`codegen_matrix::CODEC_MESSAGE_BACKENDS`).
const UNREADABLE_OCTETS: Replayed = Replayed {
    suite: "unreadable_octets_suite",
    runner: env!("CARGO_BIN_EXE_unreadable_octets_suite_runner"),
    world: "",
    verdicts: "steps_over_a_cut_greeting inconc\nsteps_over_a_carry_of_no_entry inconc\n\
               hears_the_sign_behind_a_cut_carry pass\nleaves_a_cut_carry_at_the_head fail\n",
};

/// docs/adr/0242, D7 to D9: a send past a queue's capacity, an instant past
/// its test case's rounds, and `error.execution` raised by an `<assign>` and by
/// a `cond` of a component, each ending its test case with `error`.
const LIMITS: Replayed = Replayed {
    suite: "limits_suite",
    runner: env!("CARGO_BIN_EXE_limits_suite_runner"),
    world: "",
    verdicts: "fills_a_queue error\nbounces_past_the_rounds error\noverflows_in_an_assign error\n\
               overflows_in_a_cond error\n",
};

/// docs/adr/0242, D10: a message of the system under test at the instant a
/// timer expires, taken by the branch written first, and a guard that falls
/// there before anything is delivered.
const INSTANT: Replayed = Replayed {
    suite: "instant_suite",
    runner: env!("CARGO_BIN_EXE_instant_suite_runner"),
    world: "",
    verdicts: "takes_the_message_written_first pass\ntakes_the_expiry_written_first fail\n\
               guard_falls_at_that_instant error\n",
};

/// The directory of the runs of `suite`: its `traces/`, `expected_logs/` and
/// `expected_records/`.
fn runs_dir(suite: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../sce-build/tests/fixtures/test_profile/runs")
        .join(suite)
}

/// The name of every file in `dir`, sorted.
fn file_names(dir: &Path) -> Vec<String> {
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

/// A directory of the runner's `what` for `suite`, made empty.
fn out_dir(suite: &str, what: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sce-corpus-runner-{}-{suite}-{what}",
        std::process::id()
    ));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("an earlier run's logs are removed");
    }
    dir
}

/// Runs the suite's runner over every trace of `traces`, in the world that
/// selects every test case, writing its logs into `logs` and, where
/// `records` is given, its records there, and holds what it prints to the
/// verdicts it expects.
fn run_runner(replayed: &Replayed, traces: &Path, logs: &Path, records: Option<&Path>) {
    let mut command = std::process::Command::new(replayed.runner);
    command
        .arg("--trace-dir")
        .arg(traces)
        .arg("--log-dir")
        .arg(logs)
        .arg("--world")
        .arg(replayed.world);
    if let Some(records) = records {
        command.arg("--record-dir").arg(records);
    }
    let output = command.output().expect("the runner program runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        replayed.verdicts,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Holds every file the runner wrote into `written`, `<case><suffix>`, to the
/// file `<case>.json` of `expected_dir` byte for byte, its one newline aside,
/// and the set of cases written to the set of cases expected. `what` names
/// the files in a failure.
fn assert_each_is_expected(written: &Path, suffix: &str, expected_dir: &Path, what: &str) {
    let expected: Vec<String> = file_names(expected_dir)
        .iter()
        .map(|name| {
            name.strip_suffix(".json")
                .unwrap_or_else(|| panic!("the expected {what} {name} is a .json file"))
                .to_string()
        })
        .collect();
    let mut cases = Vec::new();
    for name in file_names(written) {
        let case = name
            .strip_suffix(suffix)
            .unwrap_or_else(|| panic!("the runner wrote {name}, which is no {what} of a case"));
        let path = expected_dir.join(format!("{case}.json"));
        let want = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "the case {case} has no expected {what} {}: {e}",
                path.display()
            )
        });
        let text = std::fs::read_to_string(written.join(&name)).expect("the written file is read");
        assert_eq!(
            text,
            want.strip_suffix('\n')
                .unwrap_or_else(|| panic!("the expected {what} of {case} ends in one newline")),
            "the {what} of {case} in {} is not its expected {what}",
            written.display()
        );
        cases.push(case.to_string());
    }
    assert_eq!(
        cases, expected,
        "the runner wrote a {what} of each case that has an expected {what}, and of no other"
    );
}

/// Runs the suite's runner over every trace of its directory, in the world that
/// selects every test case, and holds what it prints to the verdicts it expects,
/// every log it writes to its expected log and every record to its expected
/// record (docs/adr/0102, C-8), and each set to the set expected. Then replays
/// the records it wrote, which write the same logs again.
fn replays(replayed: &Replayed) {
    let runs = runs_dir(replayed.suite);
    let logs = out_dir(replayed.suite, "logs");
    let records = out_dir(replayed.suite, "records");
    run_runner(replayed, &runs.join("traces"), &logs, Some(&records));
    assert_each_is_expected(&logs, ".log.json", &runs.join("expected_logs"), "log");
    assert_each_is_expected(&records, ".json", &runs.join("expected_records"), "record");
    let replayed_logs = out_dir(replayed.suite, "replayed");
    run_runner(replayed, &records, &replayed_logs, None);
    assert_each_is_expected(
        &replayed_logs,
        ".log.json",
        &runs.join("expected_logs"),
        "log",
    );
    for dir in [logs, records, replayed_logs] {
        std::fs::remove_dir_all(&dir).expect("the runner's files are removed");
    }
}

#[test]
fn the_boundary_suite_replays_to_its_expected_logs() {
    replays(&BOUNDARY);
}

#[test]
fn the_instant_suite_replays_to_its_expected_logs() {
    replays(&INSTANT);
}

#[test]
fn the_limits_suite_replays_to_its_expected_logs() {
    replays(&LIMITS);
}

#[test]
fn the_job_suite_replays_to_its_expected_logs() {
    replays(&JOB);
}

#[test]
fn the_orders_suite_replays_to_its_expected_logs() {
    replays(&ORDERS);
}

#[test]
fn the_nested_suite_replays_to_its_expected_logs() {
    replays(&NESTED);
}

#[test]
fn the_cookie_suite_replays_to_its_expected_logs() {
    replays(&COOKIE);
}

#[test]
fn the_keepalive_suite_replays_to_its_expected_logs() {
    replays(&KEEPALIVE);
}

#[test]
fn the_unreadable_octets_suite_replays_to_its_expected_logs() {
    replays(&UNREADABLE_OCTETS);
}
