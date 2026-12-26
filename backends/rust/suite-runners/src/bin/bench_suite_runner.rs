// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The program of the generated suite `bench_suite`, which a test manager
//! starts and asks what the suite takes of a person (docs/adr/0247). It is the
//! suite's unit's `main`, which sce-codegen writes from
//! `sce-build/tests/fixtures/test_profile/bench/bench_suite.scxml`; this target
//! only makes it a program.
//!
//! ```text
//! bench_suite_runner --managed
//! ```

fn main() -> std::process::ExitCode {
    sce_rust_scenarios::integration::static_datamodel::bench_suite::main()
}
