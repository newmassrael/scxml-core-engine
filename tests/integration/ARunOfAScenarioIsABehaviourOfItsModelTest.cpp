// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C++ lane's runs of the scenarios of the sce-static fixtures that docs/formal
// has a model of (StaticOverflow, StaticWrappingCounter, StaticHostCall,
// docs/adr/0156, D17), each step's data with them, recorded as the trace
// `sce-codegen formal traces` judges a behaviour of the document's model. The twin
// of the Rust lane's a_run_of_the_*_scenario_is_the_recorded_run_of_its_model
// (backends/rust/tests/tests/a_run_is_a_behaviour_of_its_model.rs).
//
// Each test replays one scenario through the scenario suite's own replay
// (integration/static_scenarios/StaticScenarioReplay.h), which holds every value
// the scenario expects, with the machine's trace port set before it starts, and
// holds what the port was told to the recorded run docs/formal/traces.json declares
// of that model, byte for byte (w3c/run_traces/RecordedRun.h).
//
// This program builds the machines with `SCE_TRACE_PORT=1` (tests/CMakeLists.txt);
// static_datamodel_generated_cpp_test replays the same scenarios on them built with
// nothing set. Recording again, after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 ctest -R static_datamodel_trace_port_cpp
// then `sce-codegen formal traces --manifest docs/formal/traces.json`, and read the
// diff of the recorded runs.

#include <string>

#include <gtest/gtest.h>

#include "core/TracePort.h"
#include "integration/static_scenarios/StaticScenarioReplay.h"
#include "integration/static_scenarios/hosts/static_host_call.h"
#include "static_host_call_sm.h"
#include "static_host_call_sm_saved.h"
#include "static_overflow_sm.h"
#include "static_overflow_sm_saved.h"
#include "static_wrapping_counter_sm.h"
#include "static_wrapping_counter_sm_saved.h"
#include "w3c/run_traces/RecordedRun.h"

namespace SCE::Tests {
namespace {

using ::SCE::Core::RunTrace;
using ::SCE::Core::TraceStep;

/// The ctest pattern of the program that records these runs.
constexpr const char *kRecordWith = "static_datamodel_trace_port_cpp";

/// What the trace port of `Machine` was told while the scenario of that name was
/// replayed on it.
template <typename Machine> RunTrace scenarioRun(const std::string &scenario) {
    static_assert(Machine::HAS_TRACE_PORT, "this program is built with SCE_TRACE_PORT=1 (tests/CMakeLists.txt)");
    RunTrace trace;
    StaticScenario::replay<Machine>(scenario, [&trace](const TraceStep &step) { trace.push(step); });
    return trace;
}

// The scenario of static_overflow, whose second `up` fails and is refused, is the
// recorded run of its model, each step's variables with it.
TEST(ARunOfAScenarioIsABehaviourOfItsModel, TheOverflowScenarioIsTheRecordedRunOfItsModel) {
    RunTraceRecording::holdsToTheRecordedRun(
        "StaticOverflow", scenarioRun<::SCE::Generated::static_overflow::static_overflow>("static_overflow"),
        kRecordWith);
}

// The scenario of static_wrapping_counter, which wraps, saturates and ends, is the
// recorded run of its model.
TEST(ARunOfAScenarioIsABehaviourOfItsModel, TheWrappingScenarioIsTheRecordedRunOfItsModel) {
    RunTraceRecording::holdsToTheRecordedRun(
        "StaticWrappingCounter",
        scenarioRun<::SCE::Generated::static_wrapping_counter::static_wrapping_counter>("static_wrapping_counter"),
        kRecordWith);
}

// The scenario of static_host_call, each call of its host told with its arguments,
// is the recorded run of its model; the host is still handed each call, which the
// scenario's `host_calls` are read from.
TEST(ARunOfAScenarioIsABehaviourOfItsModel, TheHostCallScenarioIsTheRecordedRunOfItsModel) {
    RunTraceRecording::holdsToTheRecordedRun(
        "StaticHostCall", scenarioRun<::SCE::Generated::static_host_call::static_host_call>("static_host_call"),
        kRecordWith);
}

}  // namespace
}  // namespace SCE::Tests
