// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// ARCHITECTURE.md "Engine Threading": the C++ Interpreter's scheduler delivers a
// delayed send on a thread of its own, and that thread then runs the macrostep.
// A host waiting for the machine asks where it stands while that happens, and
// cannot know that it does. So what a host reads of a run is written under a lock
// and read as a copy taken under it, and the end of a run is published whole
// before the machine says it has stopped.
//
// The end was written and read bare, and one of the W3C programs that wait for a
// delayed send died in about every third run of them under ThreadSanitizer: the
// program's own thread asks for the terminal state every ten milliseconds, and
// the ask had to fall between the write and the next lock the two threads share.
//
// The cases leave nothing to that. The host's thread asks without a pause, from
// before the send comes due until the run has ended, so every write of the
// scheduler's thread has a read of the host's just before it, and ThreadSanitizer
// finds the two unordered whatever the timing. `scripts/gate
// cpp-thread-safe-suites` runs them so. In every other build they hold the
// answers themselves to what the document can give.

#include "events/EventDispatcherImpl.h"
#include "events/EventSchedulerImpl.h"
#include "events/EventTargetFactoryImpl.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/StateMachine.h"
#include "scripting/ScriptEngineProvider.h"

#include <chrono>
#include <functional>
#include <gtest/gtest.h>
#include <memory>
#include <set>
#include <string>
#include <thread>
#include <vector>

namespace SCE::Tests {

namespace {

class ARunIsReadWhileAnotherThreadDrivesIt : public ::testing::Test {
protected:
    void SetUp() override {
        engine_ = &ScriptEngineProvider::getScriptEngine();
        engine_->reset();
    }

    void TearDown() override {
        for (const auto &machine : machines_) {
            machine->stop();
        }
        machines_.clear();
        if (engine_) {
            engine_->shutdown();
        }
    }

    /// A machine of @p scxml with a scheduler, a raiser and a dispatcher of its
    /// own, not yet started.
    std::shared_ptr<StateMachine> prepare(const std::string &scxml) {
        auto sm = std::make_shared<StateMachine>(ScriptEngineProvider::getScriptEngine());
        auto scheduler = std::make_shared<EventSchedulerImpl>(
            [](const EventDescriptor &event, std::shared_ptr<IEventTarget> target, const std::string &) -> bool {
                return target->send(event).get().isSuccess;
            });
        auto raiser = std::make_shared<EventRaiserImpl>();
        raiser->setScheduler(scheduler);
        sm->setEventRaiser(raiser);
        sm->setEventDispatcher(
            std::make_shared<EventDispatcherImpl>(scheduler, std::make_shared<EventTargetFactoryImpl>(raiser)));
        EXPECT_TRUE(sm->loadSCXMLFromString(scxml)) << "the document did not load";
        schedulers_.push_back(scheduler);
        raisers_.push_back(raiser);
        machines_.push_back(sm);
        return sm;
    }

    /// Ask @p done until it says so, without a pause between two asks; whether it
    /// did within a minute, which a run of the sends below takes a fraction of
    /// under ThreadSanitizer too.
    static bool askUntil(const std::function<bool()> &done) {
        const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(60);
        while (!done()) {
            if (std::chrono::steady_clock::now() > deadline) {
                return false;
            }
            // Gives way and waits for nothing: with one core the scheduler's
            // thread runs only so, and in a WASM build it is where this thread
            // serves what another one writes out.
            std::this_thread::yield();
        }
        return true;
    }

    IScriptEngine *engine_ = nullptr;
    std::vector<std::shared_ptr<EventSchedulerImpl>> schedulers_;
    std::vector<std::shared_ptr<EventRaiserImpl>> raisers_;
    std::vector<std::shared_ptr<StateMachine>> machines_;
};

}  // namespace

// A hundred short runs of one machine, each ended by a send that comes due a
// millisecond after the host's event, in the one final or the other by turns, so
// the end of the run before is never the answer. Half of the rounds wait for
// `isInFinalState()` and half for `isRunning()` to be false: whichever says the
// run is over, `terminalState()` names the final it ended in.
TEST_F(ARunIsReadWhileAnotherThreadDrivesIt, TheEndOfARunIsReadWholeAsSoonAsItIsSaid) {
    constexpr int ROUNDS = 100;
    auto sm = prepare(R"scxml(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript"
       initial="asked" name="an_end_is_read_from_another_thread">
  <state id="asked">
    <transition event="left" target="going_left"/>
    <transition event="right" target="going_right"/>
  </state>
  <state id="going_left">
    <onentry>
      <send event="due" delay="1ms"/>
    </onentry>
    <transition event="due" target="the_run_ended_on_the_left"/>
  </state>
  <state id="going_right">
    <onentry>
      <send event="due" delay="1ms"/>
    </onentry>
    <transition event="due" target="the_run_ended_on_the_right"/>
  </state>
  <final id="the_run_ended_on_the_left"/>
  <final id="the_run_ended_on_the_right"/>
</scxml>)scxml");

    for (int round = 0; round < ROUNDS; ++round) {
        ASSERT_TRUE(sm->start()) << "round " << round;
        ASSERT_FALSE(sm->isInFinalState()) << "round " << round << " started with the end of the run before";
        ASSERT_EQ(sm->terminalState().value_or("<none>"), "<none>") << "round " << round;

        const bool left = round % 2 == 0;
        const bool byTheFinal = round % 4 < 2;
        (void)sm->processEvent(left ? "left" : "right");
        ASSERT_TRUE(askUntil([&sm, byTheFinal] { return byTheFinal ? sm->isInFinalState() : !sm->isRunning(); }))
            << "round " << round << " did not end; the machine is in '" << sm->getCurrentState() << "'";
        ASSERT_EQ(sm->terminalState().value_or("<none>"),
                  left ? "the_run_ended_on_the_left" : "the_run_ended_on_the_right")
            << "round " << round << " was over, by " << (byTheFinal ? "isInFinalState()" : "isRunning()")
            << ", and its end was another";
    }
}

// One run of some two hundred macrosteps, every one of them on the scheduler's
// thread, while the host's thread reads all that a drive records. Each reading is
// one the document can give, the counts never go back, and once the run has ended
// they are the run's own.
TEST_F(ARunIsReadWhileAnotherThreadDrivesIt, WhatADriveRecordsIsReadAsACopy) {
    constexpr int TURNS = 100;
    // Out of the state that counts and back, for each turn, and to the end.
    constexpr int TRANSITIONS = 2 * TURNS + 1;
    const std::string counting = "the_state_that_counts_its_turns";
    const std::string waiting = "the_state_that_waits_for_a_turn";
    const std::string ended = "the_run_has_taken_all_its_turns";
    auto sm = prepare(R"scxml(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript"
       initial="the_state_that_counts_its_turns" name="a_record_is_read_from_another_thread">
  <datamodel>
    <data id="taken" expr="0"/>
  </datamodel>
  <state id="the_state_that_counts_its_turns">
    <onentry>
      <send event="due" delay="1ms">
        <param name="from" expr="'the state that counts its turns'"/>
      </send>
    </onentry>
    <transition event="due" cond="taken &lt; )scxml" +
                      std::to_string(TURNS) + R"scxml(" target="the_state_that_waits_for_a_turn">
      <assign location="taken" expr="taken + 1"/>
    </transition>
    <transition event="due" target="the_run_has_taken_all_its_turns"/>
  </state>
  <state id="the_state_that_waits_for_a_turn">
    <onentry>
      <send event="due" delay="1ms">
        <param name="from" expr="'the state that waits for a turn'"/>
      </send>
    </onentry>
    <transition event="due" target="the_state_that_counts_its_turns"/>
  </state>
  <final id="the_run_has_taken_all_its_turns"/>
</scxml>)scxml");

    // The first reading that no moment of this run has, or empty.
    std::string wrong;
    int events = 0;
    int transitions = 0;
    const auto read = [&] {
        const std::string source = sm->getLastTransitionSource();
        if (!source.empty() && source != counting && source != waiting) {
            wrong = "getLastTransitionSource() answered '" + source + "'";
        }
        const std::string target = sm->getLastTransitionTarget();
        if (!target.empty() && target != counting && target != waiting && target != ended) {
            wrong = "getLastTransitionTarget() answered '" + target + "'";
        }
        const int index = sm->getLastTransitionIndex();
        if (index < -1 || index > 1) {
            wrong = "getLastTransitionIndex() answered " + std::to_string(index);
        }
        for (const std::vector<TransitionDescriptorString> &described :
             {sm->getLastEnabledTransitions(), sm->getLastOptimalTransitions()}) {
            for (const TransitionDescriptorString &transition : described) {
                if ((transition.source != counting && transition.source != waiting) || transition.event != "due") {
                    wrong = "a transition of the last selection is '" + transition.source + "' by '" +
                            transition.event + "'";
                }
            }
        }
        (void)sm->getCurrentEventData();
        const StateMachine::Statistics statistics = sm->getStatistics();
        if (statistics.totalEvents < events || statistics.totalTransitions < transitions) {
            wrong = "getStatistics() went back to " + std::to_string(statistics.totalEvents) + " event(s) and " +
                    std::to_string(statistics.totalTransitions) + " transition(s)";
        }
        events = statistics.totalEvents;
        transitions = statistics.totalTransitions;
        if (!statistics.currentState.empty() && statistics.currentState != counting &&
            statistics.currentState != waiting && statistics.currentState != ended) {
            wrong = "getStatistics() says the machine is in '" + statistics.currentState + "'";
        }
    };

    ASSERT_TRUE(sm->start());
    ASSERT_TRUE(askUntil([&] {
        read();
        return !wrong.empty() || sm->isInFinalState();
    })) << "the run did not end after "
        << events << " event(s)";
    EXPECT_EQ(wrong, "");

    read();
    EXPECT_EQ(wrong, "");
    EXPECT_EQ(events, TRANSITIONS);
    EXPECT_EQ(transitions, TRANSITIONS);
    EXPECT_EQ(sm->getStatistics().failedTransitions, 0);
    EXPECT_EQ(sm->getLastTransitionSource(), counting);
    EXPECT_EQ(sm->getLastTransitionTarget(), ended);
    EXPECT_EQ(sm->getLastTransitionIndex(), 1);
}

// A hundred children, each invoked and cancelled on the scheduler's thread, while
// the host's thread asks which there are and reads the one it is given. The
// parent leaves the invoking state on an event its child sends a millisecond
// after it is entered, so in every turn there is a child for the host to see and
// no thread that runs. The answer names no child but one of the document's, never
// two at once, and none once the run has ended.
//
// The question is asked many times over before anything else is: the machine's
// other answers are taken under locks the drive takes too, which would order the
// question behind the drive's last step and hide that nothing else does.
TEST_F(ARunIsReadWhileAnotherThreadDrivesIt, WhichChildrenItHasIsReadWhileTheyComeAndGo) {
    constexpr int TURNS = 100;
    constexpr int QUESTIONS = 32;
    const std::string waits = "the_child_waits";
    auto sm = prepare(R"scxml(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript"
       initial="the_state_with_a_child" name="children_are_read_from_another_thread">
  <datamodel>
    <data id="taken" expr="0"/>
  </datamodel>
  <state id="the_state_with_a_child">
    <invoke type="scxml" id="the_child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript"
               initial="the_child_waits" name="a_child_that_waits_to_be_cancelled">
          <state id="the_child_waits">
            <onentry>
              <send target="#_parent" event="seen_long_enough" delay="1ms"/>
            </onentry>
          </state>
        </scxml>
      </content>
    </invoke>
    <transition event="seen_long_enough" cond="taken &lt; )scxml" +
                      std::to_string(TURNS - 1) + R"scxml(" target="the_state_without_one">
      <assign location="taken" expr="taken + 1"/>
    </transition>
    <transition event="seen_long_enough" target="the_run_has_had_all_its_children"/>
  </state>
  <state id="the_state_without_one">
    <onentry>
      <send event="due" delay="1ms"/>
    </onentry>
    <transition event="due" target="the_state_with_a_child"/>
  </state>
  <final id="the_run_has_had_all_its_children"/>
</scxml>)scxml");

    // The first answer that no moment of this run has, or empty.
    std::string wrong;
    std::set<std::string> seen;
    const auto read = [&] {
        const std::vector<std::shared_ptr<StateMachine>> children = sm->getInvokedChildren();
        if (children.size() > 1) {
            wrong = std::to_string(children.size()) + " children at once";
        }
        for (const auto &child : children) {
            // None between two states: before its start and once it is cancelled.
            const std::string state = child->getCurrentState();
            if (!state.empty() && state != waits) {
                wrong = "a child is in '" + state + "'";
            }
            if (child->isInFinalState()) {
                wrong = "a child that has no <final> ended in '" + child->terminalState().value_or("<none>") + "'";
            }
            if (!child->getInvokedChildren().empty()) {
                wrong = "a child that invokes nothing has a child";
            }
            seen.insert(child->getSessionId());
        }
    };

    ASSERT_TRUE(sm->start());
    ASSERT_TRUE(askUntil([&] {
        for (int question = 0; question < QUESTIONS; ++question) {
            read();
        }
        return !wrong.empty() || sm->isInFinalState();
    })) << "the run did not end after the host saw "
        << seen.size() << " child(ren)";
    EXPECT_EQ(wrong, "");

    EXPECT_TRUE(sm->getInvokedChildren().empty()) << "the run has ended, and a child of it is left";
    EXPECT_GT(seen.size(), 0u) << "the host never saw a child, so this case read none";
    EXPECT_LE(seen.size(), static_cast<size_t>(TURNS));
}

}  // namespace SCE::Tests
