// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A run that ended leaves nothing for the next run its machine starts
// (docs/adr/0132) — Interpreter path. A start after a run empties the internal
// queue and cancels the delayed sends the ended run left: a run the host stops
// has its `<onexit>` raise with no loop left to take what it raised, and a run
// that ends with a delayed send waiting leaves it to come due in whatever run
// follows. Before this, a second `start` delivered both to the new run. A run
// that ended in a top-level final already emptied its internal queue
// (`recordUnseenQueuedEvents`), which the first case holds; the macrostep budget
// was already whole at every start.
//
// Sibling of `ANewRunTakesNothingAnEndedRunLeftAotTest.cpp` (C++ AOT).
//
// Fixture: tests/integration/a_new_run_takes_nothing_an_ended_run_left.scxml

#include "events/EventDispatcherImpl.h"
#include "events/EventSchedulerImpl.h"
#include "events/EventTargetFactoryImpl.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/StateMachine.h"
#include "scripting/ScriptEngineProvider.h"

#include <chrono>
#include <fstream>
#include <gtest/gtest.h>
#include <memory>
#include <sstream>
#include <string>

#ifndef SCE_PROJECT_ROOT
#define SCE_PROJECT_ROOT "."
#endif

namespace SCE {
namespace Tests {

class ANewRunTakesNothingAnEndedRunLeftTest : public ::testing::Test {
protected:
    void SetUp() override {
        engine_ = &ScriptEngineProvider::getScriptEngine();
        engine_->reset();

        const std::string fixture =
            std::string(SCE_PROJECT_ROOT) + "/tests/integration/a_new_run_takes_nothing_an_ended_run_left.scxml";
        std::ifstream in(fixture);
        ASSERT_TRUE(in.is_open()) << "fixture not readable: " << fixture;
        std::ostringstream buffer;
        buffer << in.rdbuf();

        sm_ = std::make_shared<StateMachine>(*engine_);
        // The scheduler's clock is the test's: a delayed send comes due when the
        // test moves it, and never on its own.
        scheduler_ = std::make_shared<EventSchedulerImpl>(
            [](const EventDescriptor &event, std::shared_ptr<IEventTarget> target, const std::string &) -> bool {
                try {
                    return target->send(event).get().isSuccess;
                } catch (...) {
                    return false;
                }
            });
        scheduler_->setMode(SchedulerMode::MANUAL);
        eventRaiser_ = std::make_shared<EventRaiserImpl>();
        eventRaiser_->setScheduler(scheduler_);
        eventRaiser_->setImmediateMode(false);
        sm_->setEventRaiser(eventRaiser_);
        sm_->setEventDispatcher(
            std::make_shared<EventDispatcherImpl>(scheduler_, std::make_shared<EventTargetFactoryImpl>(eventRaiser_)));

        ASSERT_TRUE(sm_->loadSCXMLFromString(buffer.str()));
        ASSERT_TRUE(sm_->start());
        eventRaiser_->processQueuedEvents();
        ASSERT_TRUE(sm_->isStateActive("idle")) << "the start's macrostep takes boot's eventless transition";
    }

    void TearDown() override {
        sm_.reset();
        if (engine_) {
            engine_->shutdown();
        }
    }

    /// The host hands the machine @p event and lets it take it.
    void deliver(const char *event) {
        ASSERT_TRUE(sm_->raiseExternalEvent(event, ""));
        eventRaiser_->processQueuedEvents();
    }

    /// The machine started again, with whatever is queued for it taken.
    void startAgain() {
        ASSERT_TRUE(sm_->start());
        eventRaiser_->processQueuedEvents();
    }

    std::string describe() const {
        std::string active;
        for (const auto &s : sm_->getActiveStates()) {
            active += " " + s;
        }
        return "active:[" + active + " ] running=" + (sm_->isRunning() ? "true" : "false");
    }

    IScriptEngine *engine_ = nullptr;
    std::shared_ptr<StateMachine> sm_;
    std::shared_ptr<EventSchedulerImpl> scheduler_;
    std::shared_ptr<EventRaiserImpl> eventRaiser_;
};

/// A run that ended in a top-level final with the event its last transition
/// raised still queued leaves that event to no one: started again, the machine
/// rests in `idle`, where `leftover` would have moved it.
TEST_F(ANewRunTakesNothingAnEndedRunLeftTest, ARunThatEndedInItsFinalLeavesNoRaisedEvent) {
    deliver("finish");
    ASSERT_EQ(sm_->terminalState().value_or(""), "done") << describe();

    startAgain();
    EXPECT_TRUE(sm_->isStateActive("idle")) << "the new run took the event the ended run raised. " << describe();
}

/// A run the host stops exits `armed`, whose `<onexit>` raises `leftover` with no
/// loop left to take it. The next run is delivered none of it.
TEST_F(ANewRunTakesNothingAnEndedRunLeftTest, AStoppedRunLeavesNoEventItsExitRaised) {
    deliver("arm");
    ASSERT_TRUE(sm_->isStateActive("armed")) << describe();

    sm_->stop();
    startAgain();
    EXPECT_TRUE(sm_->isStateActive("idle"))
        << "the new run took the event the stopped run's exit raised. " << describe();
}

/// A run that ended with a delayed send still waiting leaves it to no one: the
/// new run reaches the moment it was due and is not delivered it.
TEST_F(ANewRunTakesNothingAnEndedRunLeftTest, ARunThatEndedLeavesNoDelayedSend) {
    deliver("wait");
    ASSERT_TRUE(sm_->isStateActive("waiting")) << describe();
    deliver("finish");
    ASSERT_EQ(sm_->terminalState().value_or(""), "done") << describe();

    startAgain();
    scheduler_->advanceTime(std::chrono::milliseconds(2000));
    eventRaiser_->processQueuedEvents();
    EXPECT_TRUE(sm_->isStateActive("idle"))
        << "the new run was delivered the send the ended run armed a second before it ended. " << describe();
}

}  // namespace Tests
}  // namespace SCE
