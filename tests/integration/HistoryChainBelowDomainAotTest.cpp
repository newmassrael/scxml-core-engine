// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a deep history standing for another
// history enters none of the active ancestors of what it stands for. C++ AOT
// path.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Sibling of `HistoryChainBelowDomainTest.cpp` (Interpreter channel); both engines compute the
// entry set through `sce/engine/procedures.h`, and each is held to the clause.
//
// Fixture:
// integration_resources/history_chain_below_domain/history_chain_below_domain.scxml
//
// Regeneration: automatic at CMake build time via
// `sce_generate_static_integration_test(history_chain_below_domain ...)`
// under `${CMAKE_CURRENT_BINARY_DIR}/integration_static_generated/`.

#include "history_chain_below_domain_sm.h"
#include "scripting/ScriptEngineProvider.h"

#include <algorithm>
#include <gtest/gtest.h>
#include <memory>
#include <string>
#include <vector>

namespace SCE::Tests {

namespace {

using SM = SCE::Generated::history_chain_below_domain::history_chain_below_domain;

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

TEST(HistoryChainBelowDomainAotTest, AChainOfHistoriesTakenBelowItsParentEntersNoActiveAncestor) {
    SM sm;
    if constexpr (SM::PolicyType::NEEDS_SCRIPT_ENGINE) {
        sm.setScriptEngine(std::shared_ptr<::SCE::IScriptEngine>(&::SCE::ScriptEngineProvider::getScriptEngine(),
                                                                 [](::SCE::IScriptEngine *) {}));
    }

    EXPECT_EQ(sm.initialize(), std::nullopt);

    sm.processEvent(SM::Event::F);
    sm.processEvent(SM::Event::G);
    sm.processEvent(SM::Event::E);

    // Each state once: a configuration that holds a state twice is as wrong as
    // one that misses it.
    const std::vector<SM::State> expected = {SM::State::Z,  SM::State::P, SM::State::A,
                                             SM::State::A1, SM::State::R, SM::State::B2};
    EXPECT_EQ(sm.getPolicy().getActiveStates().size(), expected.size())
        << "after f, g, e, Appendix D as docs/adr/0191 amends it gives Z, P, A, A1, R, B2. active: " << describe(sm);
    for (const auto state : expected) {
        EXPECT_EQ(countActive(sm, state), 1)
            << sm.getPolicy().getStateName(state) << " is not active once after f, g, e. active: " << describe(sm);
    }
    EXPECT_EQ(countActive(sm, SM::State::A2), 0) << "A2 is active after f, g, e. active: " << describe(sm);
    EXPECT_EQ(countActive(sm, SM::State::B1), 0) << "B1 is active after f, g, e. active: " << describe(sm);

    sm.processEvent(SM::Event::Check);

    EXPECT_EQ(sm.terminalState(), SM::State::Settled)
        << "`check` did not carry the machine to the top-level `settled`. The document lands "
           "each clause in a `<final>` of its own: `failEnteredAgain` (a state was entered while "
           "it was active), `failRefilled` (B1 was entered again by the fill of a region that "
           "was active), `failTarget` (A1 was not entered exactly twice), `failSteps` (A2 or B2 "
           "was not entered exactly once). ended in:"
        << (sm.terminalState() ? sm.getPolicy().getStateName(*sm.terminalState()) : "(still running)")
        << ", active: " << describe(sm);
}

}  // namespace SCE::Tests
