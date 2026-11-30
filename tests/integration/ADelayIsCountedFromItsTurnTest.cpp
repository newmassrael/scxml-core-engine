// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A turn of the Interpreter reads its clock once, as it opens, and every delay and
// deadline of the turn is counted from that reading, the one `_x.now_ms` gives
// (docs/adr/0172, D3) — as the generated engines' turns do
// (`StaticExecutionEngine::beginTurn`, Rust's `Engine::begin_turn` and
// `Engine::tick_in_turn`).
//
// What the cases hold:
//
//   * two `<send delay>`s of one `<onentry>`, with the host taking its time between
//     them, come due in the order of their delays: counted from each send, the later
//     send came due the later by the time the host took, so two sends the document
//     ordered one way came due the other way;
//   * a delayed send that comes due while a turn runs is not taken by that turn, but
//     by the next, which the machine opens once the turn has ended: an event the turn
//     sends itself afterwards comes first, as on a generated engine, where a turn takes
//     only what was due at its reading;
//   * the deadline of a host-run invocation started in a turn is counted from the
//     turn's reading too.
//
// Time is the host's in every case: the manual clock, moved by the host's `stall`,
// and the wall-clock path read through a clock source the host moves
// (`EventSchedulerImpl::setClockSource`), so no verdict depends on how fast the
// machine running the test is.

#include "events/EventDispatcherImpl.h"
#include "events/EventSchedulerImpl.h"
#include "events/EventTargetFactoryImpl.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/INativeActionHost.h"
#include "runtime/StateMachine.h"
#include "scripting/ScriptEngineProvider.h"

#include <atomic>
#include <chrono>
#include <functional>
#include <gtest/gtest.h>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <thread>
#include <vector>

namespace SCE {
namespace Tests {

namespace {

/// `late` is armed first and waits longer; the host takes its time before `early`
/// is armed. Each event, when it is taken, tells the host its name.
constexpr const char *TWO_SENDS = R"(<?xml version="1.0" encoding="UTF-8"?>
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

/// `due` is armed for 100ms; the host's `stall` passes 300ms, in which `due` comes
/// due and is released; then the turn sends itself `after` at once.
constexpr const char *DUE_IN_THE_TURN = R"(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="ecmascript" initial="armed">
  <state id="armed">
    <onentry>
      <send event="due" delay="100ms"/>
      <sce:action name="stall" effect="notice"/>
      <send event="after"/>
    </onentry>
    <transition event="due"><sce:action name="due" effect="notice"/></transition>
    <transition event="after"><sce:action name="after" effect="notice"/></transition>
  </state>
</scxml>
)";

/// The type the host runs the invocation of, which never ends by itself.
constexpr const char *HOST_TYPE = "x-sce-host";

/// The host's `stall` passes 200ms before the state's invocation starts, at the end
/// of the turn's macrostep, with a deadline of 300ms.
constexpr const char *HOST_RUN_DEADLINE = R"(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="ecmascript" initial="waiting">
  <state id="waiting">
    <onentry>
      <sce:action name="stall" effect="notice"/>
    </onentry>
    <invoke type="x-sce-host" id="job">
      <param name="_sce_deadline_ms" expr="300"/>
    </invoke>
    <transition event="error.invoke.job" target="timedOut"/>
  </state>
  <state id="timedOut"/>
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

    /// The machine of `document`, its delays armed on `scheduler` and its actions
    /// performed by `host`, with `beforeStart` done to it, started.
    void start(const char *document, const std::shared_ptr<EventSchedulerImpl> &scheduler,
               const std::shared_ptr<StallingHost> &host,
               const std::function<void(StateMachine &)> &beforeStart = nullptr) {
        machine_ = std::make_shared<StateMachine>(*engine_);
        raiser_ = std::make_shared<EventRaiserImpl>();
        raiser_->setScheduler(scheduler);
        raiser_->setImmediateMode(false);
        machine_->setEventRaiser(raiser_);
        machine_->setEventDispatcher(
            std::make_shared<EventDispatcherImpl>(scheduler, std::make_shared<EventTargetFactoryImpl>(raiser_)));
        machine_->setNativeActionHost(host);
        if (beforeStart) {
            beforeStart(*machine_);
        }
        ASSERT_TRUE(machine_->loadSCXMLFromString(document));
        ASSERT_TRUE(machine_->start());
        raiser_->processQueuedEvents();
    }

    /// Whether `host` has been told `count` events within a few seconds: on the
    /// wall-clock path what the scheduler releases is delivered on its own threads.
    /// The time waited decides nothing: the host's clock does not move meanwhile.
    bool told(const StallingHost &host, std::size_t count) {
        const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(5);
        while (std::chrono::steady_clock::now() < deadline) {
            raiser_->processQueuedEvents();
            if (host.taken().size() >= count) {
                return true;
            }
            std::this_thread::sleep_for(std::chrono::milliseconds(5));
        }
        return false;
    }

    IScriptEngine *engine_ = nullptr;
    std::shared_ptr<StateMachine> machine_;
    std::shared_ptr<EventRaiserImpl> raiser_;
};

// The wall-clock path, its clock the host's: `stall` moves it on 200ms between the
// two sends. Counted from the turn, `early` comes due at 300ms and `late` at 400ms;
// counted from each send, `early` came due at 500ms, after `late`. At 350ms the one
// is due and the other cannot be, whatever the threads that deliver them do.
TEST_F(ADelayIsCountedFromItsTurnTest, TwoSendsOfOneTurnComeDueInTheOrderOfTheirDelaysOnTheWallClock) {
    const auto scheduler = schedulerIn(SchedulerMode::AUTOMATIC);
    const auto clock = std::make_shared<std::atomic<int64_t>>(0);
    scheduler->setClockSource([clock] { return std::chrono::milliseconds(clock->load()); });
    const auto moveTo = [clock, scheduler](int64_t ms) {
        clock->store(ms);
        scheduler->clockAdvanced();
    };
    const auto host = std::make_shared<StallingHost>([moveTo] { moveTo(200); });
    start(TWO_SENDS, scheduler, host);

    moveTo(350);
    ASSERT_TRUE(told(*host, 1)) << "nothing came due by 350ms";
    EXPECT_EQ(host->taken(), (std::vector<std::string>{"early"}))
        << "at 350ms the send armed for 300ms after the turn opened has come due, and the one armed for 400ms "
           "has not";

    moveTo(400);
    ASSERT_TRUE(told(*host, 2)) << "the send armed for 400ms did not come due at 400ms";
    EXPECT_EQ(host->taken(), (std::vector<std::string>{"early", "late"}));
}

// A manual clock: the host's stall moves the clock on by 200ms inside the turn. Both
// deadlines are read off the turn's one reading, 0: at 350ms `early` (due at 300) has
// come due and `late` (due at 400) has not, and at 400ms `late` has. Counted from
// each send, `early` came due at 500ms, and nothing had at 350.
TEST_F(ADelayIsCountedFromItsTurnTest, TwoSendsOfOneTurnAreCountedFromOneReadingOnAManualClock) {
    const auto scheduler = schedulerIn(SchedulerMode::MANUAL);
    const auto host =
        std::make_shared<StallingHost>([scheduler] { scheduler->advanceTime(std::chrono::milliseconds(200)); });
    start(TWO_SENDS, scheduler, host);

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

// `due` comes due at 100ms, while the start's turn, opened at 0, runs: the stall's
// 300ms release it. The turn does not take it, and takes `after`, which it sent
// itself; the turn the machine opens once the start's has ended, at 300ms, takes
// `due`. Taken in the turn that was running, `due` came first.
TEST_F(ADelayIsCountedFromItsTurnTest, AnEventThatComesDueWhileATurnRunsWaitsForTheNextTurn) {
    const auto scheduler = schedulerIn(SchedulerMode::MANUAL);
    const auto host =
        std::make_shared<StallingHost>([scheduler] { scheduler->advanceTime(std::chrono::milliseconds(300)); });
    start(DUE_IN_THE_TURN, scheduler, host);

    EXPECT_EQ(host->taken(), (std::vector<std::string>{"after", "due"}))
        << "a turn takes only what was due at the reading it opened with; what came due while it ran is the next "
           "turn's, which the machine opens when this one ends";
}

// The deadline of a host-run invocation the start's turn begins is counted from the
// turn's reading, 0, and not from the moment the invocation starts, 200ms on: it comes
// due at 300ms, so at 299ms the invocation still runs and at 350ms it has timed out.
// Counted from the start, it came due at 500ms.
TEST_F(ADelayIsCountedFromItsTurnTest, AHostRunInvocationsDeadlineIsCountedFromItsTurn) {
    const auto scheduler = schedulerIn(SchedulerMode::MANUAL);
    const auto host =
        std::make_shared<StallingHost>([scheduler] { scheduler->advanceTime(std::chrono::milliseconds(200)); });
    start(HOST_RUN_DEADLINE, scheduler, host, [](StateMachine &machine) {
        machine.registerInvoker(HOST_TYPE, [](const HostInvokeEvent &) { return std::optional<HostInvokeResponse>(); });
    });
    ASSERT_EQ(machine_->getCurrentState(), "waiting");

    scheduler->advanceTime(std::chrono::milliseconds(99));
    raiser_->processQueuedEvents();
    EXPECT_EQ(machine_->getCurrentState(), "waiting") << "at 299ms the invocation's deadline, 300ms, has not passed";

    scheduler->advanceTime(std::chrono::milliseconds(51));
    raiser_->processQueuedEvents();
    EXPECT_EQ(machine_->getCurrentState(), "timedOut")
        << "at 350ms the deadline of 300ms after the turn opened has passed";
}

}  // namespace Tests
}  // namespace SCE
