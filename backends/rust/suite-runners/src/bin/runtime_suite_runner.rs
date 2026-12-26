// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The runner program of the generated suite `runtime_suite`
//! (docs/SCE_TTCN3_LANE.md §4): every test case a world selects, run against
//! its recorded input trace, its canonical test log written beside the others.
//! The program is the suite's unit's `main`, which sce-codegen writes from
//! `sce-build/tests/fixtures/test_profile/runtime/runtime_suite.scxml`; this
//! target only makes it a program, as a crate that holds a generated suite
//! does.
//!
//! ```text
//! runtime_suite_runner --trace-dir <dir> --log-dir <dir> [--record-dir <dir>] [--world <feature>,...] [--module-parameter <id>=<value>]...
//! ```

fn main() -> std::process::ExitCode {
    sce_rust_scenarios::integration::static_datamodel::runtime_suite::main()
}
