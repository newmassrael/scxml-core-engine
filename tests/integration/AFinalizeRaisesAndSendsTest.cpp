// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// §scxml-6.5: a `<finalize>` holds executable content, and what a `<raise>` or
// a `<send>` in it does is what either does anywhere else — Interpreter path.
//
// The body runs when an event of the child arrives, before the parent selects
// on it. A `<raise>` there puts its event on the parent's internal queue, so
// it is taken after the child's event, in the same macrostep, and before any
// later external event. A `<send>` there leaves the parent: here it goes to
// the child, which answers it.
//
// The generated backends run a `<finalize>` as one script and refuse a body
// that holds either element (`reject_unscripted_finalize` in
// `sce-build/crates/emit/src/generator.rs`), so this engine is the one that runs it.

#include "events/EventDispatcherImpl.h"
#include "events/EventSchedulerImpl.h"
#include "events/EventTargetFactoryImpl.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/StateMachine.h"
#include "scripting/ScriptEngineProvider.h"

#include <chrono>
#include <gtest/gtest.h>
#include <string>
#include <thread>

namespace SCE {
namespace Tests {

namespace {

// The child says `ping` as it starts and answers `ack` with `acked`. The
// parent's `<finalize>`, for `ping` only, raises `raisedInFinalize` and sends
// `ack` to the child. The parent stays in `running`, whose invoke would be
// cancelled on exit, and walks its children in the order the events must
// arrive: `ping`, then the raised event, then `acked`.
const char *const kDocument = R"SCXML(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript"
       initial="running" name="a_finalize_raises_and_sends">
    <state id="running" initial="awaitPing">
        <onentry>
            <send event="timeout" delay="5s"/>
        </onentry>
        <invoke type="scxml" id="kid">
            <content>
                <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                       datamodel="ecmascript" initial="ready">
                    <state id="ready">
                        <transition target="waiting">
                            <send target="#_parent" event="ping"/>
                        </transition>
                    </state>
                    <state id="waiting">
                        <transition event="ack" target="done">
                            <send target="#_parent" event="acked"/>
                        </transition>
                    </state>
                    <final id="done"/>
                </scxml>
            </content>
            <finalize>
                <if cond="_event.name === 'ping'">
                    <raise event="raisedInFinalize"/>
                    <send target="#_kid" event="ack"/>
                </if>
            </finalize>
        </invoke>
        <state id="awaitPing">
            <transition event="ping" target="awaitRaised"/>
            <transition event="raisedInFinalize" target="failRaisedBeforeThePing"/>
        </state>
        <state id="awaitRaised">
            <transition event="raisedInFinalize" target="awaitAcked"/>
            <transition event="acked" target="failAckedBeforeTheRaise"/>
        </state>
        <state id="awaitAcked">
            <transition event="acked" target="pass"/>
        </state>
        <transition event="timeout" target="failTimeout"/>
        <transition event="error.*" target="failError"/>
    </state>
    <final id="pass"/>
    <final id="failRaisedBeforeThePing"/>
    <final id="failAckedBeforeTheRaise"/>
    <final id="failTimeout"/>
    <final id="failError"/>
</scxml>
)SCXML";

}  // namespace

class AFinalizeRaisesAndSendsTest : public ::testing::Test {
protected:
    void SetUp() override {
        engine_ = &ScriptEngineProvider::getScriptEngine();
        engine_->reset();
    }

    void TearDown() override {
        if (engine_) {
            engine_->shutdown();
        }
    }

    IScriptEngine *engine_;
};

TEST_F(AFinalizeRaisesAndSendsTest, TheRaiseIsTakenAfterTheChildsEventAndTheSendReachesTheChild) {
    auto sm = std::make_shared<StateMachine>(ScriptEngineProvider::getScriptEngine());

    // The child answers through `#_parent`, the parent reaches the child through
    // `#_kid`, and the verdict's clock is a delayed `<send>`: the dispatcher
    // chain is required.
    auto scheduler = std::make_shared<EventSchedulerImpl>(
        [](const EventDescriptor &event, std::shared_ptr<IEventTarget> target, const std::string &) -> bool {
            try {
                return target->send(event).get().isSuccess;
            } catch (...) {
                return false;
            }
        });
    auto eventRaiser = std::make_shared<EventRaiserImpl>();
    eventRaiser->setScheduler(scheduler);
    eventRaiser->setImmediateMode(false);
    sm->setEventRaiser(eventRaiser);
    sm->setEventDispatcher(
        std::make_shared<EventDispatcherImpl>(scheduler, std::make_shared<EventTargetFactoryImpl>(eventRaiser)));

    ASSERT_TRUE(sm->loadSCXMLFromString(kDocument));
    ASSERT_TRUE(sm->start());

    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(15);
    while (std::chrono::steady_clock::now() < deadline) {
        if (!sm->isRunning()) {
            break;
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    }

    ASSERT_FALSE(sm->isRunning()) << "the parent did not halt within 15s, though its own timeout is 5s";

    const std::string reached = sm->terminalState().value_or("");
    EXPECT_NE(reached, "failRaisedBeforeThePing")
        << "the event the `<finalize>` raised was taken before the child's event it ran for: a `<raise>` "
        << "puts its event on the internal queue, which is read after the child's event is taken.";
    EXPECT_NE(reached, "failAckedBeforeTheRaise")
        << "the child's answer was taken before the event the `<finalize>` raised: an internal event is "
        << "taken before any later external one.";
    EXPECT_NE(reached, "failTimeout")
        << "the parent never took the raised event or the child's answer: the `<finalize>`'s `<raise>` or "
        << "its `<send>` to the child did nothing.";
    EXPECT_NE(reached, "failError") << "an error event was raised while the `<finalize>` ran or the child answered.";
    EXPECT_EQ(reached, "pass");
}

}  // namespace Tests
}  // namespace SCE
