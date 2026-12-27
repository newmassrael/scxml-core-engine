// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The runner program of the generated suite `runtime_suite`
// (docs/SCE_TTCN3_LANE.md §4): every test case a world selects, run against
// its recorded input trace, its canonical test log written beside the others.
// The program is the suite's header's `main`, which sce-codegen writes from
// sce-build/tests/fixtures/test_profile/runtime/runtime_suite.scxml; this file
// only makes it a program, as a build that holds a generated suite does. The
// Rust twin is backends/rust/suite-runners/src/bin/runtime_suite_runner.rs.
//
//   runtime_suite_runner --trace-dir <dir> --log-dir <dir> [--record-dir <dir>]
//       [--world <feature>,...] [--module-parameter <id>=<value>]...

#include "runtime_suite.h"

int main(int argc, char **argv) {
    return SCE::Generated::RuntimeSuite::main(argc, argv);
}
