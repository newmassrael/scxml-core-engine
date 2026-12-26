// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `InvokeExecutor::cancelInvokesForSession` cancels each invocation it tracks for
// a session. It walked the list of their ids while every cancel took its own id
// out of that list, so the walk stepped over the invocation after each one it
// cancelled and read past what was left: of three it cancelled two and said two.
//
// The machine cancels an invocation when it leaves its state, one at a time
// (`InvokeExecutor::cancelInvoke`), so no document meets this; a host that starts
// several of them by `executeInvokes` does.

#include "events/EventDispatcherImpl.h"
#include "events/EventSchedulerImpl.h"
#include "events/EventTargetFactoryImpl.h"
#include "model/InvokeNode.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/InvokeExecutor.h"
#include "runtime/StateMachine.h"
#include "scripting/ScriptEngineProvider.h"

#include <gtest/gtest.h>
#include <memory>
#include <string>
#include <vector>

namespace SCE::Tests {

namespace {

class EveryInvocationOfASessionIsCancelled : public ::testing::Test {
protected:
    void SetUp() override {
        engine_ = &ScriptEngineProvider::getScriptEngine();
        engine_->reset();
    }

    void TearDown() override {
        sm_.reset();
        if (engine_) {
            engine_->shutdown();
        }
    }

    IScriptEngine *engine_ = nullptr;
    std::shared_ptr<StateMachine> sm_;
};

}  // namespace

TEST_F(EveryInvocationOfASessionIsCancelled, ThreeOfOneSessionAreThreeCancelled) {
    sm_ = std::make_shared<StateMachine>(ScriptEngineProvider::getScriptEngine());
    auto scheduler = std::make_shared<EventSchedulerImpl>(
        [](const EventDescriptor &event, std::shared_ptr<IEventTarget> target, const std::string &) -> bool {
            return target->send(event).get().isSuccess;
        });
    auto raiser = std::make_shared<EventRaiserImpl>();
    raiser->setScheduler(scheduler);
    sm_->setEventRaiser(raiser);
    sm_->setEventDispatcher(
        std::make_shared<EventDispatcherImpl>(scheduler, std::make_shared<EventTargetFactoryImpl>(raiser)));
    ASSERT_TRUE(sm_->loadSCXMLFromString(R"scxml(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript"
       initial="the_state_that_invokes" name="a_session_with_three_invocations">
  <state id="the_state_that_invokes"/>
</scxml>)scxml"));
    ASSERT_TRUE(sm_->start());

    std::vector<std::shared_ptr<IInvokeNode>> invokes;
    for (const char *id : {"the_first", "the_second", "the_third"}) {
        auto invoke = std::make_shared<InvokeNode>(id);
        invoke->setType("scxml");
        invoke->setStateId("the_state_that_invokes");
        invoke->setContent(R"scxml(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript"
       initial="the_child_waits" name="a_child_that_waits">
  <state id="the_child_waits"/>
</scxml>)scxml");
        invokes.push_back(invoke);
    }

    InvokeExecutor *executor = sm_->getInvokeExecutor();
    ASSERT_NE(executor, nullptr);
    ASSERT_TRUE(executor->executeInvokes(invokes, sm_->getSessionId()));
    ASSERT_EQ(sm_->getInvokedChildren().size(), 3u);

    EXPECT_EQ(executor->cancelInvokesForSession(sm_->getSessionId()), 3u);
    for (const auto &invoke : invokes) {
        EXPECT_FALSE(executor->isInvokeActive(invoke->getId())) << invoke->getId() << " was not cancelled";
    }
    EXPECT_TRUE(sm_->getInvokedChildren().empty());

    EXPECT_EQ(executor->cancelInvokesForSession(sm_->getSessionId()), 0u) << "none is left to cancel";
}

}  // namespace SCE::Tests
