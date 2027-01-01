// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The replay library (scenario/Replay.h, docs/adr/0254) says what a scenario holds a machine to and
// refuses what it cannot judge: a replay that answered nothing for a step it did not look at would pass
// whatever the machine did. The committed scenarios are replayed by the suite beside this
// (static_scenarios/); here the scenarios are written to differ from the machine.

#include "static_counter_sm.h"
#include "static_counter_sm_saved.h"
#include "static_host_call_sm.h"
#include "static_host_call_sm_saved.h"

#include "integration/static_scenarios/hosts/static_host_call.h"
#include "scenario/Replay.h"

#include <memory>
#include <string>

#include <gtest/gtest.h>

namespace {

using Counter = ::SCE::Generated::static_counter::static_counter;
using HostCall = ::SCE::Generated::static_host_call::static_host_call;
using ::SCE::Scenario::Report;

Report counter(const std::string &steps, const std::string &top = "") {
    return ::SCE::Scenario::replay<Counter>(R"({"machine": "static_counter", )" + top + R"("steps": )" + steps + "}");
}

/// Whether one failure of `report` says `what` at the place `at`.
bool says(const Report &report, const std::string &at, const std::string &what) {
    for (const auto &failure : report.failures) {
        if (failure.at.find(at) != std::string::npos && failure.detail.find(what) != std::string::npos) {
            return true;
        }
    }
    return false;
}

TEST(ScenarioReplay, PassesAMachineThatHoldsEveryStep) {
    const Report report = counter(R"([{"expect": {"state": "counting", "variables": {"count": 0}}},
        {"event": "tick", "expect": {"configuration": ["counting"], "variables": {"count": 1}}}])");
    EXPECT_TRUE(report.passed()) << report.text();
}

// Red if a variable, a state or a configuration that differs is not reported, or the replay stops at
// the first step that does.
TEST(ScenarioReplay, SaysEveryStepThatDiffers) {
    const Report report = counter(R"([{"expect": {"variables": {"count": 7}}},
        {"note": "second", "event": "tick", "expect": {"state": "done"}},
        {"event": "tick", "expect": {"configuration": ["done"]}}])");
    EXPECT_EQ(report.failures.size(), 3u) << report.text();
    EXPECT_TRUE(says(report, "step 0", "variable 'count' is 0, not 7")) << report.text();
    EXPECT_TRUE(says(report, "step 1 (second)", "the current state")) << report.text();
    EXPECT_TRUE(says(report, "step 2", "the active states")) << report.text();
}

// Red if a scenario the product refuses is replayed.
TEST(ScenarioReplay, RunsNothingOfAScenarioTheProductRefuses) {
    const Report report = counter(R"([{"expect": {"varibles": {"count": 7}}}])");
    ASSERT_EQ(report.failures.size(), 1u) << report.text();
    EXPECT_TRUE(says(report, "the scenario", "unknown-member")) << report.text();
}

// Red if a scenario that states what this replay does not drive is replayed as though it did not.
TEST(ScenarioReplay, RefusesByNameWhatItDoesNotDrive) {
    EXPECT_TRUE(says(counter(R"([{"expect": {}}])", R"("open": {"n": 1}, )"), "the scenario", "docs/adr/0206"));
    EXPECT_TRUE(says(counter(R"([{"expect": {"host_state": {}}}])"), "the scenario", "reference host"));
    EXPECT_TRUE(
        says(counter(R"([{"expect": {}}])", R"("deployment": {"d": 1}, )"), "the scenario", "deployment supplies"));
}

// Red if a step that states what the host cannot answer passes.
TEST(ScenarioReplay, FailsAStepThatStatesWhatTheHostDoesNotRecord) {
    const Report calls = counter(R"([{"expect": {"host_calls": []}}])");
    EXPECT_TRUE(says(calls, "step 0", "records no calls")) << calls.text();
    const Report inputs = counter(R"([{"inputs": {"n": 1}, "expect": {}}])");
    EXPECT_TRUE(says(inputs, "step 0", "given no inputs")) << inputs.text();
    const Report child = counter(R"([{"event": "e", "invoke": "w", "expect": {}}])");
    EXPECT_TRUE(says(child, "step 0", "no child of 'w'")) << child.text();
}

// Red if a misspelt event passes, or one the scenario says is dropped does not.
TEST(ScenarioReplay, HoldsAnEventToTheMachinesEvents) {
    const Report misspelt = counter(R"([{"event": "tikc", "expect": {}}])");
    EXPECT_TRUE(says(misspelt, "step 0", "do not match 'tikc'")) << misspelt.text();
    const Report dropped = counter(R"([{"event": "tikc", "dropped": true, "expect": {"variables": {"count": 0}}}])");
    EXPECT_TRUE(dropped.passed()) << dropped.text();
}

TEST(ScenarioReplay, DrivesTheRestoredMachine) {
    const Report report = counter(R"([{"event": "tick", "expect": {"variables": {"count": 1}}},
        {"restore": true, "event": "tick", "expect": {"variables": {"count": 2}}}])");
    EXPECT_TRUE(report.passed()) << report.text();
}

// Red if a machine whose host records is restored, which would read the first host's record of the
// second machine.
TEST(ScenarioReplay, DoesNotRestoreAMachineWhoseHostRecords) {
    ::SCE::Tests::StaticScenario::ScenarioHosts<HostCall> hosts;
    const Report report = ::SCE::Scenario::replay<HostCall>(
        R"({"machine": "static_host_call", "steps": [{"restore": true, "expect": {}}]})", hosts);
    EXPECT_TRUE(says(report, "step 0", "not restored")) << report.text();
}

// Red if a resumed child is counted as a new start of its invoke, which would give what it sends
// after a restore another `start` than the saved one.
TEST(ScenarioReplay, AResumedChildKeepsTheStartItWasToldBy) {
    const auto sent = std::make_shared<::SCE::Scenario::json>(::SCE::Scenario::json::array());
    ::SCE::Scenario::ChildRouters<> routers(sent);
    const auto factory = routers.factory();
    factory("w", "")->send("#p", "e", "", "", "");
    routers.resuming([&factory] { factory("w", "")->send("#p", "e", "", "", ""); });
    factory("w", "")->send("#p", "e", "", "", "");
    ASSERT_EQ(sent->size(), 3u);
    EXPECT_EQ(sent->at(0).at("start"), 1);
    EXPECT_EQ(sent->at(1).at("start"), 1);
    EXPECT_EQ(sent->at(2).at("start"), 2);
}

}  // namespace
