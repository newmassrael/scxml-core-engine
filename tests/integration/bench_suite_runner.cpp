// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The runner program of the generated suite `bench_suite` (docs/SCE_TTCN3_LANE.md §4),
// as runtime_suite_runner.cpp is of runtime_suite: a script's, which replays recorded
// traces, and with `--managed` a test manager's (docs/adr/0247). sce-codegen writes the
// suite's header from sce-build/tests/fixtures/test_profile/bench/bench_suite.scxml.
// The Rust twin is backends/rust/suite-runners/src/bin/bench_suite_runner.rs.

#include "bench_suite.h"

int main(int argc, char **argv) {
    return SCE::Generated::BenchSuite::main(argc, argv);
}
