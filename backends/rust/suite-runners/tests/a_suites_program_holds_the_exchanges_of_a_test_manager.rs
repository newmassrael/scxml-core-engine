// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The programs of the generated suites, started as a test manager starts them
//! (docs/adr/0247), and held to the exchanges written by hand under
//! `sce-build/tests/fixtures/test_run_exchanges/` and to what a live link and a
//! process of its own do to a run. What each is held to is written once for every
//! backend, in `tools/test-run/hold_exchanges.py`; this names the programs of the
//! Rust one. A program with no system adapter is the suite's own runner; one with an
//! adapter is `src/bin/scripted_adapter_runner.rs`.
//!
//! On a system that is no POSIX one the programs refuse a test manager
//! (docs/adr/0247, D11), so there is no exchange to hold them to.

#![cfg(unix)]

use std::path::Path;
use std::process::{Command, Output};

use sce_rust_runtime::test::TEST_RUN_RUNTIME_DIGEST;

/// The driver, given the programs `programs` of the suites with no adapter, which has
/// run to its end.
fn driver(programs: &[(&str, &str)]) -> Output {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/test-run/hold_exchanges.py");
    let mut driver = Command::new("python3");
    // No compiled copy is left beside the sources.
    driver.arg("-B").arg(path);
    driver.args(["--backend", "rust"]);
    driver.args(["--generator", TEST_RUN_RUNTIME_DIGEST]);
    driver.args(["--scripted", env!("CARGO_BIN_EXE_scripted_adapter_runner")]);
    for (suite, program) in programs {
        driver.arg("--program").arg(format!("{suite}={program}"));
    }
    driver
        .output()
        .expect("python3 runs tools/test-run/hold_exchanges.py")
}

/// Every exchange a suite's program writes, said by the program itself, and every live
/// check: none is owed.
#[test]
fn the_programs_of_the_suites_hold_every_exchange() {
    let held = driver(&[
        ("bench_suite", env!("CARGO_BIN_EXE_bench_suite_runner")),
        (
            "boundary_suite",
            env!("CARGO_BIN_EXE_boundary_suite_runner"),
        ),
        ("job_suite", env!("CARGO_BIN_EXE_job_suite_runner")),
        (
            "keepalive_suite",
            env!("CARGO_BIN_EXE_keepalive_suite_runner"),
        ),
        ("runtime_suite", env!("CARGO_BIN_EXE_runtime_suite_runner")),
        (
            "unreadable_octets_suite",
            env!("CARGO_BIN_EXE_unreadable_octets_suite_runner"),
        ),
    ]);
    let said = String::from_utf8_lossy(&held.stdout);
    let complaints = String::from_utf8_lossy(&held.stderr);
    assert!(held.status.success(), "{said}{complaints}");
    assert!(said.ends_with(" 0 failed, 0 owed\n"), "{said}");
}

/// A program that does not say what an exchange holds is told from one that does: the
/// one of another suite answers in its own name, and a suite with no program is not
/// passed over.
#[test]
fn a_program_that_says_something_else_does_not_hold_the_exchange() {
    let held = driver(&[
        ("job_suite", env!("CARGO_BIN_EXE_job_suite_runner")),
        ("runtime_suite", env!("CARGO_BIN_EXE_job_suite_runner")),
    ]);
    let said = String::from_utf8_lossy(&held.stdout);
    let complaints = String::from_utf8_lossy(&held.stderr);
    assert_eq!(held.status.code(), Some(1), "{said}{complaints}");
    for line in [
        "held    refuses_two_values\n",
        "FAILED  passes: frame 1 differs\n",
        "FAILED  fails: no program of the suite boundary_suite is given\n",
        "FAILED  says_who_it_is: it is the program of runtime_suite: ",
    ] {
        assert!(said.contains(line), "{line:?} is in\n{said}");
    }
}
