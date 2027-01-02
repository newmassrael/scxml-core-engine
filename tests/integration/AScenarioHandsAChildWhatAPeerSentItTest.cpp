// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An input of a scenario that names a child (docs/adr/0261, D5), replayed by the C++ lane on the
// placard of the properties judge's fixtures, whose child is the standard record list: the event
// reaches the child through the router the machine's host gave it, and the child tells its parent, as
// the model the judge composes has it. The twin of the Rust lane's test of the same name; what gives
// the machine its inputs and holds its run is w3c/run_traces/ScenarioReplay.h, as it is for the
// turnstile's scenarios.
//
// This program builds the machine with `SCE_TRACE_PORT=1` (tests/CMakeLists.txt). Recording the lane's
// runs again, after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 ctest -R static_datamodel_trace_port_cpp
//
// Fixture: sce-build/tests/fixtures/formal_properties/placard.scxml

#include "placard_sm.h"
#include "placard_sm_saved.h"
#include "w3c/run_traces/ScenarioReplay.h"

#include <gtest/gtest-spi.h>
#include <gtest/gtest.h>

#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace SCE::Tests {
namespace {

using Placard = ::SCE::Generated::placard::placard;
using ScenarioReplay::Input;
using ScenarioReplay::InputKind;

/// Turns red if the lane's child tells its parent another event or other data than the model's copy
/// does, or the input is handed to the machine.
TEST(AScenarioHandsAChildWhatAPeerSentIt, EachScenarioOfThePlacardsChildIsItsRunOnTheCppLane) {
    ScenarioReplay::eachScenarioIsItsRun<Placard>(
        SCE_PROJECT_ROOT "/sce-build/tests/fixtures/formal_properties/child_scenarios",
        "the placard's two documents and by hand", "static_datamodel_trace_port_cpp");
}

/// Replays an input for a child of a name the placard runs none of.
void replayAnEventForNoChild() {
    std::string run;
    ScenarioReplay::replay<Placard>("lists", {Input{InputKind::Arrive, 1, "record_list.close", "", "lists"}}, run);
}

/// A scenario whose input names a child the machine does not run is not replayed in part.
TEST(AScenarioHandsAChildWhatAPeerSentIt, AnEventForAChildThatDoesNotRunIsRefused) {
    EXPECT_FATAL_FAILURE(replayAnEventForNoChild(), "no child of `lists` is running");
}

/// An input's `invoke` names a child of an event from outside, each id of its path written.
TEST(AScenarioHandsAChildWhatAPeerSentIt, AnInvokeThatNamesNoChildIsRefused) {
    const auto scenario = [](const std::string &kind, const std::string &invoke) {
        return R"({"inputs": [{"kind": ")" + kind + R"(", "invoke": )" + invoke +
               R"(, "after": 1, "event": "go", "data": null}]})";
    };
    const std::vector<std::pair<std::string, std::string>> unnamed = {
        {"arrive", "null"}, {"arrive", "\"\""}, {"arrive", "\"peer//inner\""}, {"arrive", "1"}, {"due", "\"list\""}};
    for (const auto &[kind, invoke] : unnamed) {
        std::string why;
        EXPECT_FALSE(ScenarioReplay::readInputs(scenario(kind, invoke), why).has_value()) << kind << " " << invoke;
        EXPECT_NE(why.find("names the child"), std::string::npos) << kind << " " << invoke << ": " << why;
    }
    std::string why;
    const auto read = ScenarioReplay::readInputs(scenario("arrive", "\"peer/inner\""), why);
    ASSERT_TRUE(read.has_value()) << why;
    EXPECT_EQ(*read, (std::vector<Input>{Input{InputKind::Arrive, 1, "go", "", "peer/inner"}}));
}

}  // namespace
}  // namespace SCE::Tests
