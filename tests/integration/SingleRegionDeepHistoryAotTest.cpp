// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a parallel state of one region is
// entered with its region when its own deep history is taken from inside it.
// C++ AOT path.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Sibling of `SingleRegionDeepHistoryTest.cpp` (Interpreter channel); both engines compute the
// entry set through `sce/engine/procedures.h`, and each is held to the clause.
//
// Fixture:
// integration_resources/single_region_deep_history/single_region_deep_history.scxml
//
// Regeneration: automatic at CMake build time via
// `sce_generate_static_integration_test(single_region_deep_history ...)`
// under `${CMAKE_CURRENT_BINARY_DIR}/integration_static_generated/`.

#include "scripting/ScriptEngineProvider.h"
#include "single_region_deep_history_sm.h"

#include <algorithm>
#include <gtest/gtest.h>
#include <memory>
#include <string>
#include <vector>

namespace SCE::Tests {

namespace {

using SM = SCE::Generated::single_region_deep_history::single_region_deep_history;

/// How many times the configuration holds `state`: once where it is active.
long countActive(SM &sm, SM::State state) {
    const auto active = sm.getPolicy().getActiveStates();
    return static_cast<long>(std::count(active.begin(), active.end(), state));
}

/// Rendered into every failure message.
std::string describe(SM &sm) {
    std::string out = "[";
    for (const auto state : sm.getPolicy().getActiveStates()) {
        if (out.size() > 1) {
            out += " | ";
        }
        out += sm.getPolicy().getStateName(state);
    }
    return out + "]";
}

}  // namespace

TEST(SingleRegionDeepHistoryAotTest, ADeepHistoryOfAParallelStateOfOneRegionEntersTheParallelState) {
    SM sm;
    if constexpr (SM::PolicyType::NEEDS_SCRIPT_ENGINE) {
        sm.setScriptEngine(std::shared_ptr<::SCE::IScriptEngine>(&::SCE::ScriptEngineProvider::getScriptEngine(),
                                                                 [](::SCE::IScriptEngine *) {}));
    }

    EXPECT_EQ(sm.initialize(), std::nullopt);

    sm.processEvent(SM::Event::E);

    // Each state once: a configuration that holds a state twice is as wrong as
    // one that misses it.
    const std::vector<SM::State> expected = {SM::State::P, SM::State::A, SM::State::A1};
    EXPECT_EQ(sm.getPolicy().getActiveStates().size(), expected.size())
        << "after e, Appendix D as docs/adr/0191 amends it gives p, a, a1. active: " << describe(sm);
    for (const auto state : expected) {
        EXPECT_EQ(countActive(sm, state), 1)
            << sm.getPolicy().getStateName(state) << " is not active once after e. active: " << describe(sm);
    }
    EXPECT_EQ(countActive(sm, SM::State::A2), 0) << "a2 is active after e. active: " << describe(sm);

    sm.processEvent(SM::Event::Check);

    EXPECT_EQ(sm.terminalState(), SM::State::Settled)
        << "`check` did not carry the machine to the top-level `settled`. The document lands "
           "each clause in a `<final>` of its own: `failParent` (p was not entered again: the "
           "recommendation's second domain, computed after h recorded a1, is a, so the region "
           "was entered below a parallel state left inactive), `failRegion` (a or a1 was not "
           "entered exactly once more). ended in:"
        << (sm.terminalState() ? sm.getPolicy().getStateName(*sm.terminalState()) : "(still running)")
        << ", active: " << describe(sm);
}

}  // namespace SCE::Tests
