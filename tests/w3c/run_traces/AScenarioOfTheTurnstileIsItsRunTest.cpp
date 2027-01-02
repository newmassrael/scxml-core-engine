// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Each scenario of the properties judge's turnstile, replayed by the C++ lane
// (docs/adr/0115, D15 and the converse of D8). A scenario is the run TLC gave of
// a violation or a witness, with the events its environment put on the external
// queue and the data each carries; this program gives the machine those events, on a manual clock, with its
// trace port on, and holds the run the port is told to the recorded run
// `<name>.cpp.json` beside the scenario, byte for byte.
// `sce_build::formal::replay` judges each recorded run to be the scenario's, step
// for step (sce-build/tests/a_scenario_is_the_run_of_every_lane.rs), as it judges
// the Rust and the C11 lanes'. The twin of the Rust lane's
// `a_scenario_of_the_turnstile_is_its_run` and of the C11 lane's
// `c11_a_scenario_of_the_turnstile_is_its_run`.
//
// What gives the machine its inputs and holds its run is ScenarioReplay.h.
//
// The scenarios are written by `sce-codegen formal properties --scenarios
// sce-build/tests/fixtures/formal_properties/scenarios`, and the paths the model
// gives as the turnstile's tests (docs/adr/0156, D16), replayed the same way, by
// `sce-codegen formal paths --suite sce-build/tests/fixtures/formal_properties/paths`.
// Recording the lane's runs again, after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 ctest -R cpp_a_scenario_of_the_turnstile_is_its_run
//
// Fixture: sce-build/tests/fixtures/formal_properties/turnstile.scxml

#include "turnstile_sm.h"
#include "w3c/run_traces/ScenarioReplay.h"

#include <gtest/gtest.h>

#ifndef SCE_FORMAL_SCENARIOS_DIR
#error "SCE_FORMAL_SCENARIOS_DIR names sce-build/tests/fixtures/formal_properties/scenarios; the build defines it"
#endif
#ifndef SCE_FORMAL_PATHS_DIR
#error "SCE_FORMAL_PATHS_DIR names sce-build/tests/fixtures/formal_properties/paths; the build defines it"
#endif

namespace SCE::Tests {
namespace {

using Turnstile = SCE::Generated::turnstile::turnstile;

/// The ctest pattern of the program that records these runs.
constexpr const char *kRecordWith = "cpp_a_scenario_of_the_turnstile_is_its_run";

}  // namespace

TEST(AScenarioOfTheTurnstileIsItsRun, EachScenarioOfTheTurnstileIsItsRunOnTheCppLane) {
    ScenarioReplay::eachScenarioIsItsRun<Turnstile>(SCE_FORMAL_SCENARIOS_DIR,
                                                    "sce-codegen formal properties --scenarios", kRecordWith);
}

/// Each path of the turnstile's suite, the model's own test of it (docs/adr/0156, D16).
TEST(AScenarioOfTheTurnstileIsItsRun, EachPathOfTheTurnstileIsItsRunOnTheCppLane) {
    ScenarioReplay::eachScenarioIsItsRun<Turnstile>(SCE_FORMAL_PATHS_DIR, "sce-codegen formal paths --suite",
                                                    kRecordWith);
}

}  // namespace SCE::Tests
