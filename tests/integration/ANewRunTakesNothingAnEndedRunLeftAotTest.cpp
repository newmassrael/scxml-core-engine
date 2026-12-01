// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A run that ended leaves nothing for the next run its engine starts
// (docs/adr/0132) — C++ AOT path. `initialize` empties the internal queue and
// the delayed-send queue an ended run left, and the macrostep it begins has its
// whole budget, while the count of macrosteps stopped at the budget is the
// engine's over its life. Before this, a second `initialize` delivered the ended
// run's raised events and delayed sends to the new run, and a run stopped in a
// macrostep its budget cut short started again with that macrostep still
// stopped.
//
// Sibling of `ANewRunTakesNothingAnEndedRunLeftTest.cpp` (Interpreter) and of
// the Rust runtime's `a_new_run_takes_nothing_an_ended_run_left.rs`.
//
// Fixture: tests/integration/a_new_run_takes_nothing_an_ended_run_left.scxml
//
// Regeneration: automatic at CMake build time via
// `sce_generate_static_integration_test(a_new_run_takes_nothing_an_ended_run_left ...)`
// under `${CMAKE_CURRENT_BINARY_DIR}/integration_static_generated/`.

#include "a_new_run_takes_nothing_an_ended_run_left_sm.h"
#include "common/SceClock.h"
#include "scripting/ScriptEngineProvider.h"

#include <gtest/gtest.h>
#include <memory>
#include <optional>

namespace SCE::Tests {

namespace {

using SM = SCE::Generated::a_new_run_takes_nothing_an_ended_run_left::a_new_run_takes_nothing_an_ended_run_left;

/// A machine on a clock the test moves, started.
std::unique_ptr<SM> started() {
    auto sm = std::make_unique<SM>();
    sm->setClock(std::make_shared<SCE::ManualClock>(0));
    if constexpr (SM::PolicyType::NEEDS_SCRIPT_ENGINE) {
        sm->setScriptEngine(std::shared_ptr<::SCE::IScriptEngine>(&::SCE::ScriptEngineProvider::getScriptEngine(),
                                                                  [](::SCE::IScriptEngine *) {}));
    }
    EXPECT_EQ(sm->initialize(), std::nullopt);
    return sm;
}

}  // namespace

/// A run that ended in a top-level final with the event its last transition
/// raised still queued leaves that event to no one: started again, the machine
/// rests in `idle`, where `leftover` would have moved it.
TEST(ANewRunTakesNothingAnEndedRunLeftAotTest, ARunThatEndedInItsFinalLeavesNoRaisedEvent) {
    auto sm = started();
    ASSERT_EQ(sm->getCurrentState(), SM::State::Idle) << "the start's macrostep takes boot's eventless transition";

    sm->processEvent(SM::Event::Finish);
    ASSERT_EQ(sm->terminalState(), SM::State::Done) << "`finish` ends the run in the top-level final";

    EXPECT_EQ(sm->initialize(), std::nullopt);
    EXPECT_EQ(sm->getCurrentState(), SM::State::Idle) << "the new run took the event the ended run raised";
    EXPECT_FALSE(sm->terminalState().has_value()) << "the new run has not ended";

    // The event is one the new run takes when it is its own.
    sm->processEvent(SM::Event::Leftover);
    EXPECT_EQ(sm->getCurrentState(), SM::State::Moved);
}

/// A run the host stops exits `armed`, whose `<onexit>` raises `leftover` with no
/// loop left to take it. The next run is delivered none of it.
TEST(ANewRunTakesNothingAnEndedRunLeftAotTest, AStoppedRunLeavesNoEventItsExitRaised) {
    auto sm = started();
    sm->processEvent(SM::Event::Arm);
    ASSERT_EQ(sm->getCurrentState(), SM::State::Armed);

    sm->stop();
    EXPECT_EQ(sm->initialize(), std::nullopt);
    EXPECT_EQ(sm->getCurrentState(), SM::State::Idle) << "the new run took the event the stopped run's exit raised";
}

/// A run that ended with a delayed send still waiting leaves it to no one: the
/// new run reaches the moment it was due and is not delivered it.
TEST(ANewRunTakesNothingAnEndedRunLeftAotTest, ARunThatEndedLeavesNoDelayedSend) {
    auto sm = started();
    sm->processEvent(SM::Event::Wait);
    ASSERT_EQ(sm->getCurrentState(), SM::State::Waiting);
    sm->processEvent(SM::Event::Finish);
    ASSERT_EQ(sm->terminalState(), SM::State::Done);

    EXPECT_EQ(sm->initialize(), std::nullopt);
    sm->advanceTimeMs(2000);
    EXPECT_EQ(sm->getCurrentState(), SM::State::Idle)
        << "the new run was delivered the send the ended run armed a second before it ended";
}

/// A run stopped inside a macrostep its budget cut short starts again with the
/// budget whole: the start's own macrostep takes boot's eventless transition,
/// and the count of macrosteps stopped at the budget is kept.
TEST(ANewRunTakesNothingAnEndedRunLeftAotTest, ANewRunBeginsItsMacrostepWithTheWholeBudget) {
    auto sm = started();
    sm->processEvent(SM::Event::Spin);
    ASSERT_EQ(sm->truncatedMacrosteps(), 1u) << "the eventless cycle is stopped at the budget";

    sm->stop();
    EXPECT_EQ(sm->initialize(), std::nullopt);
    EXPECT_EQ(sm->getCurrentState(), SM::State::Idle)
        << "the start's macrostep was refused by the budget the stopped run spent";
    EXPECT_EQ(sm->truncatedMacrosteps(), 1u) << "the count is the engine's over its life";
}

}  // namespace SCE::Tests
