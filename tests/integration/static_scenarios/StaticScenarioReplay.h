// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The suite's replay of an engine-neutral scenario against a generated C++ machine
// (`datamodel="sce-static"`, docs/SCE_ACCEPTED_SUBSET.md §2.15): the library's replay
// (scenario/Replay.h, docs/adr/0254), which reads the scenario's format and drives the machine, with
// what this suite adds to it: the scenario's file, the host each machine is replayed with, the count
// of the allocations the machine makes (AllocationCount.h) and a googletest failure for what differs.
//
// A scenario (`sce-build/tests/fixtures/static_datamodel/scenarios/*.json`) is data, and which machine
// it replays is its own `machine`: the build makes one translation unit per machine from the scenario
// directory (`StaticScenarioMachineTest.cpp.in`, `sce_add_static_scenario_suite` in
// tests/CMakeLists.txt), so a scenario added to the directory is replayed with no edit here, and no
// unit holds more than one machine. The replay used to read each variable through a reader written
// per machine, with a converter per record type; every one of those had to be compiled where the
// replay was, and the 76 machines they reached made one translation unit that took 20.57 GB to
// compile (measured 2026-10-23), more than the hosted runner holds.
//
// A machine whose host takes part in its run (one with `<sce:action>`s, one that states a duty, one
// whose children are given hosts) is built through a specialization of `ScenarioHosts` for its type,
// in `hosts/<machine>.h` beside this file, which the machine's unit includes when it exists. Every
// other machine is replayed with no host.

#pragma once

#include <string>
#include <utility>

#include <gtest/gtest.h>
#include <nlohmann/json.hpp>

#include "integration/static_scenarios/AllocationCount.h"
#include "scenario/Replay.h"

namespace SCE::Tests::StaticScenario {

using json = nlohmann::json;
using ::SCE::Scenario::ChildHostBook;
using ::SCE::Scenario::settleRounds;

/// The text of the scenario of that name, read from its file.
std::string readScenarioText(const std::string &scenario);

/// The host `Machine` is replayed with. The primary template is the machine with no host; a machine
/// whose host takes part in its run specializes this in `hosts/<machine>.h`, with the members the
/// library's replay reads (scenario/Replay.h).
template <typename Machine> struct ScenarioHosts : ::SCE::Scenario::MachineAlone<Machine> {};

/// What the library tells the suite where it runs: the allocations of the machine are counted apart
/// from those its host makes writing down what it was asked.
struct AllocationProbe {
    struct MachineScope {
        AllocationsOf allocations{Side::Machine};
    };

    struct HostScope {
        AllocationsOf allocations{Side::Host};
    };

    std::string scenario;

    void afterStep(const std::string &step) {
        reportAllocations(scenario, step);
    }
};

/// Replay the scenario of that name against `Machine`.
///
/// `port`, when set, is told each step of the run (docs/adr/0156, D17), so a run held to every value
/// the scenario states is recorded too
/// (tests/integration/ARunOfAScenarioIsABehaviourOfItsModelTest.cpp).
template <typename Machine> void replay(const std::string &name, ::SCE::Core::TracePort port = {}) {
    ScenarioHosts<Machine> hosts;
    ::SCE::Scenario::Options options;
    options.port = std::move(port);
    const ::SCE::Scenario::Report report =
        ::SCE::Scenario::replay<Machine>(readScenarioText(name), hosts, std::move(options), AllocationProbe{name});
    EXPECT_TRUE(report.passed()) << name << ":\n" << report.text();
}

}  // namespace SCE::Tests::StaticScenario
