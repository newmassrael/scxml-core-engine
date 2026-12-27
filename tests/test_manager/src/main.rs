// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Has the example of a test manager run the programs a backend built, each named by its
//! path, and ends with 0 where they have everything it asks of a program:
//!
//! ```text
//! sce-test-manager-suite <runtime_suite> <bench_suite> <scripted adapters>
//! ```

use std::process::ExitCode;

use sce_test_manager_suite::{not_held, Programs};

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let [runtime_suite, bench_suite, scripted] = arguments.as_slice() else {
        eprintln!(
            "sce-test-manager-suite: it takes the paths of three programs, that of \
             runtime_suite, that of bench_suite and the one with scripted adapters"
        );
        return ExitCode::from(2);
    };
    let not_held = not_held(&Programs {
        runtime_suite: runtime_suite.into(),
        bench_suite: bench_suite.into(),
        scripted: scripted.into(),
    });
    if not_held.is_empty() {
        return ExitCode::SUCCESS;
    }
    eprintln!("not held: {}", not_held.join(", "));
    ExitCode::FAILURE
}
