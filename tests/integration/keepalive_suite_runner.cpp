// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The runner program of the generated suite `keepalive_suite` (docs/SCE_TTCN3_LANE.md §4),
// as runtime_suite_runner.cpp is of runtime_suite: a script's, which replays recorded
// traces, and with `--managed` a test manager's (docs/adr/0247). sce-codegen writes the
// suite's header from sce-build/tests/fixtures/ttcn3_export/keepalive_suite.scxml.
// The Rust twin is backends/rust/suite-runners/src/bin/keepalive_suite_runner.rs.

#include "keepalive_suite.h"

int main(int argc, char **argv) {
    return SCE::Generated::KeepaliveSuite::main(argc, argv);
}
