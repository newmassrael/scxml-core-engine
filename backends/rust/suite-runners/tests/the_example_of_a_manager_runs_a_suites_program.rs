// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The example of a test manager (`examples/test_manager`) runs the programs of the
//! suites here (docs/adr/0247, order step 4). What it does with them is written once for
//! every backend, in `tests/test_manager`.

#![cfg(unix)]

use sce_test_manager_suite::{not_held, Programs};

/// The programs of this package have everything the example asks of a program.
#[test]
fn the_example_runs_the_programs_of_the_suites() {
    let programs = Programs {
        runtime_suite: env!("CARGO_BIN_EXE_runtime_suite_runner").into(),
        bench_suite: env!("CARGO_BIN_EXE_bench_suite_runner").into(),
        scripted: env!("CARGO_BIN_EXE_scripted_adapter_runner").into(),
    };
    assert_eq!(not_held(&programs), Vec::<&str>::new());
}
