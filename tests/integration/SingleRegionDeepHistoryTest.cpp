// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a parallel state of one region is
// entered with its region when its own deep history is taken from inside it.
// Interpreter path.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Sibling of `SingleRegionDeepHistoryAotTest.cpp` (C++ AOT); both engines compute the entry set
// through `sce/engine/procedures.h`, and each is held to the clause.
//
// Fixture:
// integration_resources/single_region_deep_history/single_region_deep_history.scxml

#include "events/EventDispatcherImpl.h"
#include "events/EventSchedulerImpl.h"
#include "events/EventTargetFactoryImpl.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/StateMachine.h"
#include "scripting/ScriptEngineProvider.h"

#include <algorithm>
#include <fstream>
#include <gtest/gtest.h>
#include <sstream>
#include <string>
#include <vector>

#ifndef SCE_PROJECT_ROOT
#define SCE_PROJECT_ROOT "."
#endif

namespace SCE {
namespace Tests {

class SingleRegionDeepHistoryTest : public ::testing::Test {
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

TEST_F(SingleRegionDeepHistoryTest, ADeepHistoryOfAParallelStateOfOneRegionEntersTheParallelState) {
    const std::string fixture = std::string(SCE_PROJECT_ROOT) + "/integration_resources/single_region_deep_history/"
                                                                "single_region_deep_history.scxml";
    std::ifstream in(fixture);
    ASSERT_TRUE(in.is_open()) << "canonical fixture not readable: " << fixture;
    std::ostringstream buffer;
    buffer << in.rdbuf();

    auto sm = std::make_shared<StateMachine>(ScriptEngineProvider::getScriptEngine());

    auto scheduler = std::make_shared<EventSchedulerImpl>(
        [](const EventDescriptor &event, std::shared_ptr<IEventTarget> target, const std::string &) -> bool {
            (void)event;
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

    ASSERT_TRUE(sm->loadSCXMLFromString(buffer.str()));
    ASSERT_TRUE(sm->start());

    // The configuration and the count of each state's entries, in every
    // failure message.
    const auto describe = [&sm]() {
        std::string out;
        for (const auto &s : sm->getActiveStates()) {
            out += " " + s;
        }
        auto &engine = ScriptEngineProvider::getScriptEngine();
        const auto read = [&](const char *name) {
            auto result = engine.evaluateExpression(sm->getSessionId(), name).get();
            return result.isSuccess() ? result.getValueAsString() : std::string("<unreadable>");
        };
        out += "  (";
        for (const char *counter : {"entered_p", "entered_a", "entered_a1"}) {
            out += std::string(" ") + counter + "=" + read(counter);
        }
        return out + " )";
    };

    // The raiser is in queued mode (see setImmediateMode(false) above), so each
    // event sits on the external queue until the drain runs.
    ASSERT_TRUE(sm->raiseExternalEvent("e", ""));
    eventRaiser->processQueuedEvents();

    // Each state once: a configuration that holds a state twice is as wrong as
    // one that misses it.
    std::vector<std::string> active = sm->getActiveStates();
    std::vector<std::string> expected = {"p", "a", "a1"};
    std::sort(active.begin(), active.end());
    std::sort(expected.begin(), expected.end());
    EXPECT_EQ(active, expected) << "after e, Appendix D as docs/adr/0191 amends it gives this configuration. active:"
                                << describe();

    ASSERT_TRUE(sm->raiseExternalEvent("check", ""));
    eventRaiser->processQueuedEvents();

    EXPECT_EQ(sm->terminalState().value_or(""), "settled")
        << "`check` did not carry the machine to `settled`. The document lands each clause in a "
           "`<final>` of its own: `failParent` (p was not entered again: the recommendation's "
           "second domain, computed after h recorded a1, is a, so the region was entered below a "
           "parallel state left inactive), `failRegion` (a or a1 was not entered exactly once "
           "more). active:"
        << describe();
}

}  // namespace Tests
}  // namespace SCE
