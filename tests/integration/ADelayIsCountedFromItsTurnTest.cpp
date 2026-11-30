// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A `<send delay>` is counted from the instant its turn opened at, the one reading
// of the clock `_x.now_ms` gives (docs/adr/0172, D3) — the Interpreter path.
//
// A turn is a call of the host into the machine, and the generated engines read
// their clock once as it opens and arm every delay of it from that reading
// (`StaticExecutionEngine::beginTurn`, Rust's `Engine::begin_turn`): time the host
// spends between two statements of one turn is part of no delay the document
// wrote. The Interpreter's scheduler counted each delay from the moment the send
// was armed, so a host descheduled between two `<send delay>`s of one `<onentry>`
// gave the later send the later deadline, and two sends whose delays the document
// ordered one way came due the other way, a fact about the host's scheduler and
// not the document.
//
// Here the host's `stall` stands for that: between `late`, armed for 400ms, and
// `early`, armed for 300ms, it takes 200ms. Counted from the turn, `early` comes
// due at 300 and `late` at 400; counted from each send, `early` came due at 500,
// after `late`. Once on the wall clock, where the stall is a sleep, and once on a
// manual clock, where the stall moves the clock on and the deadlines are read at
// the instants between them.

#include "events/EventDispatcherImpl.h"
#include "events/EventSchedulerImpl.h"
#include "events/EventTargetFactoryImpl.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/INativeActionHost.h"
#include "runtime/StateMachine.h"
#include "scripting/ScriptEngineProvider.h"

#include <chrono>
#include <functional>
#include <gtest/gtest.h>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

namespace SCE {
namespace Tests {

namespace {

/// `late` is armed first and waits longer; the host takes its time before `early`
/// is armed. Each event, when it is taken, tells the host its name.
constexpr const char *DOCUMENT = R"(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="ecmascript" initial="armed">
  <state id="armed">
    <onentry>
      <send event="late" delay="400ms"/>
      <sce:action name="stall" effect="notice"/>
      <send event="early" delay="300ms"/>
    </onentry>
    <transition event="early"><sce:action name="early" effect="notice"/></transition>
    <transition event="late"><sce:action name="late" effect="notice"/></transition>
  </state>
</scxml>
)";

/// A host whose `stall` runs `stall`, and that writes down every other operation it
/// is asked for, in the order asked, under the lock a scheduler's thread asks under.
class StallingHost : public INativeActionHost {
public:
    explicit StallingHost(std::function<void()> stall) : stall_(std::move(stall)) {}

    ActionRealization realization() const override {
        return ActionRealization::Simulates;
    }

    bool performNativeAction(const std::string &name, const std::vector<ScriptValue> &) override {
        if (name == "stall") {
            stall_();
            return true;
        }
        std::lock_guard<std::mutex> lock(mutex_);
        taken_.push_back(name);
        return true;
    }

    std::vector<std::string> taken() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return taken_;
    }

private:
    std::function<void()> stall_;
    mutable std::mutex mutex_;
    std::vector<std::string> taken_;
};

std::shared_ptr<EventSchedulerImpl> schedulerIn(SchedulerMode mode) {
    auto scheduler = std::make_shared<EventSchedulerImpl>(
        [](const EventDescriptor &event, std::shared_ptr<IEventTarget> target, const std::string &) -> bool {
            try {
                return target->send(event).get().isSuccess;
            } catch (...) {
                return false;
            }
        });
    scheduler->setMode(mode);
    return scheduler;
}

}  // namespace

class ADelayIsCountedFromItsTurnTest : public ::testing::Test {
protected:
    void SetUp() override {
        engine_ = &ScriptEngineProvider::getScriptEngine();
        engine_->reset();
    }

    void TearDown() override {
        machine_.reset();
        if (engine_) {
            engine_->shutdown();
        }
    }

    /// The machine of `DOCUMENT`, its delays armed on `scheduler` and its actions
    /// performed by `host`, started.
    void start(const std::shared_ptr<EventSchedulerImpl> &scheduler, const std::shared_ptr<StallingHost> &host) {
        machine_ = std::make_shared<StateMachine>(*engine_);
        raiser_ = std::make_shared<EventRaiserImpl>();
        raiser_->setScheduler(scheduler);
        raiser_->setImmediateMode(false);
        machine_->setEventRaiser(raiser_);
        machine_->setEventDispatcher(
            std::make_shared<EventDispatcherImpl>(scheduler, std::make_shared<EventTargetFactoryImpl>(raiser_)));
        machine_->setNativeActionHost(host);
        ASSERT_TRUE(machine_->loadSCXMLFromString(DOCUMENT));
        ASSERT_TRUE(machine_->start());
    }

    IScriptEngine *engine_ = nullptr;
    std::shared_ptr<StateMachine> machine_;
    std::shared_ptr<EventRaiserImpl> raiser_;
};

// The wall clock: the host sleeps between the two sends. `early` comes due at 300ms
// and `late` at 400ms after the start, whatever the sleep, so the host is told
// `early` first; counted from each send, `early` came due 200ms later, at 500ms.
TEST_F(ADelayIsCountedFromItsTurnTest, TwoSendsOfOneTurnComeDueInTheOrderOfTheirDelaysOnTheWallClock) {
    const auto host =
        std::make_shared<StallingHost>([] { std::this_thread::sleep_for(std::chrono::milliseconds(200)); });
    start(schedulerIn(SchedulerMode::AUTOMATIC), host);

    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(5);
    while (std::chrono::steady_clock::now() < deadline && host->taken().size() < 2) {
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
        raiser_->processQueuedEvents();
    }
    EXPECT_EQ(host->taken(), (std::vector<std::string>{"early", "late"}))
        << "the two delays of one <onentry> are counted from the instant its turn opened at, so the "
           "shorter one comes due first however long the host took between the two sends";
}

// A manual clock: the host's stall moves the clock on by 200ms inside the turn. Both
// deadlines are read off the turn's one reading, 0: at 350ms `early` (due at 300) has
// come due and `late` (due at 400) has not, and at 400ms `late` has. Counted from
// each send, `early` came due at 500ms, and nothing had at 350.
TEST_F(ADelayIsCountedFromItsTurnTest, TwoSendsOfOneTurnAreCountedFromOneReadingOnAManualClock) {
    const auto scheduler = schedulerIn(SchedulerMode::MANUAL);
    const auto host =
        std::make_shared<StallingHost>([scheduler] { scheduler->advanceTime(std::chrono::milliseconds(200)); });
    start(scheduler, host);

    scheduler->advanceTime(std::chrono::milliseconds(150));
    raiser_->processQueuedEvents();
    EXPECT_EQ(host->taken(), (std::vector<std::string>{"early"}))
        << "at 350ms the send armed for 300ms after the turn opened has come due, and the one armed for 400ms "
           "has not";

    scheduler->advanceTime(std::chrono::milliseconds(50));
    raiser_->processQueuedEvents();
    EXPECT_EQ(host->taken(), (std::vector<std::string>{"early", "late"}))
        << "at 400ms the send armed for 400ms after the turn opened has come due";
}

}  // namespace Tests
}  // namespace SCE
