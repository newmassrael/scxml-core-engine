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
//     turn's reading too, and one that comes due while a later turn runs is judged by
//     the turn after it;
//   * a delayed send to another session (here `#_parent`) that comes due while a turn
//     of its sender runs is delivered by the sender's next turn, as a generated engine
//     pops a routed entry of its scheduler only in a turn of the session that armed it;
//   * the queue view a debugger reads lists a send held for the next turn, marked held,
//     with the moment it came due.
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
#include "runtime/StateSnapshot.h"
#include "scripting/ScriptEngineProvider.h"

#include <atomic>
#include <chrono>
#include <functional>
#include <gtest/gtest.h>
#include <map>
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

/// The same as `DUE_IN_THE_TURN`, with the host asked to look at the queues once the
/// stall has released `due`, while the turn still runs.
constexpr const char *DUE_IN_THE_TURN_LOOKED_AT = R"(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="ecmascript" initial="armed">
  <state id="armed">
    <onentry>
      <send event="due" id="lease" delay="100ms"/>
      <sce:action name="stall" effect="notice"/>
      <sce:action name="look" effect="notice"/>
    </onentry>
    <transition event="due"><sce:action name="due" effect="notice"/></transition>
  </state>
</scxml>
)";

/// A host-run invocation with a deadline of 100ms, and an event `go` whose
/// transition passes 300ms and then sends the machine `after` at once.
constexpr const char *DEADLINE_IN_A_LATER_TURN = R"(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="ecmascript" initial="waiting">
  <state id="waiting">
    <invoke type="x-sce-host" id="job">
      <param name="_sce_deadline_ms" expr="100"/>
    </invoke>
    <transition event="go">
      <sce:action name="stall" effect="notice"/>
      <send event="after"/>
    </transition>
    <transition event="after"><sce:action name="after" effect="notice"/></transition>
    <transition event="error.invoke.job"><sce:action name="timedOut" effect="notice"/></transition>
  </state>
</scxml>
)";

/// A parent whose inline child sends it `ping` 100ms after it starts, passes 300ms,
/// and then sends it `after` at once, all in the turn the child starts in.
constexpr const char *CHILD_SENDS_ITS_PARENT = R"(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="ecmascript" initial="parenting">
  <state id="parenting">
    <invoke type="scxml" id="child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
               version="1.0" datamodel="ecmascript" initial="c">
          <state id="c">
            <onentry>
              <send target="#_parent" event="ping" delay="100ms"/>
              <sce:action name="stall" effect="notice"/>
              <send target="#_parent" event="after"/>
            </onentry>
          </state>
        </scxml>
      </content>
    </invoke>
    <transition event="ping"><sce:action name="ping" effect="notice"/></transition>
    <transition event="after"><sce:action name="after" effect="notice"/></transition>
  </state>
</scxml>
)";

/// A host whose `stall` runs `stall`, and that writes down every other operation it
/// is asked for, in the order asked, under the lock a scheduler's thread asks under.
class StallingHost : public INativeActionHost {
public:
    explicit StallingHost(std::function<void()> stall, std::map<std::string, std::function<void()>> acts = {},
                          std::shared_ptr<INativeActionHost> child = nullptr)
        : stall_(std::move(stall)), acts_(std::move(acts)), child_(std::move(child)) {}

    ActionRealization realization() const override {
        return ActionRealization::Simulates;
    }

    bool performNativeAction(const std::string &name, const std::vector<ScriptValue> &) override {
        if (name == "stall") {
            stall_();
            return true;
        }
        if (const auto act = acts_.find(name); act != acts_.end()) {
            act->second();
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

    /// A child session of the machine is given `child`.
    std::shared_ptr<INativeActionHost> hostForChild(const std::string &, const std::string &) override {
        return child_;
    }

private:
    std::function<void()> stall_;
    std::map<std::string, std::function<void()>> acts_;
    std::shared_ptr<INativeActionHost> child_;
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

// A host-run invocation's deadline comes due at 100ms, while the turn of `go`, opened at
// 0, runs: the stall's 300ms release it. That turn does not judge it, and takes
// `after`, which it sent itself; the next turn, which the machine opens once `go`'s has
// ended, judges it, and the document is told `error.invoke.job`. Judged when it was
// released, the timeout came first.
TEST_F(ADelayIsCountedFromItsTurnTest, AHostRunDeadlineThatComesDueWhileATurnRunsIsJudgedByTheNext) {
    const auto scheduler = schedulerIn(SchedulerMode::MANUAL);
    const auto host =
        std::make_shared<StallingHost>([scheduler] { scheduler->advanceTime(std::chrono::milliseconds(300)); });
    start(DEADLINE_IN_A_LATER_TURN, scheduler, host, [](StateMachine &machine) {
        machine.registerInvoker(HOST_TYPE, [](const HostInvokeEvent &) { return std::optional<HostInvokeResponse>(); });
    });

    machine_->processEvent("go");
    raiser_->processQueuedEvents();
    EXPECT_EQ(host->taken(), (std::vector<std::string>{"after", "timedOut"}))
        << "a deadline that came due while a turn ran is the next turn's to judge";
}

// A child's delayed send to its parent comes due at 100ms, while the turn the child
// starts in, opened at 0, runs. A generated engine keeps such a send in the child's
// scheduler and delivers it in a turn of the child that pops it, so it reaches the
// parent after `after`, which the child sent at once in that turn. Delivered when it
// was released, `ping` came first.
TEST_F(ADelayIsCountedFromItsTurnTest, ADelayedSendToAnotherSessionIsDeliveredByItsSendersNextTurn) {
    const auto scheduler = schedulerIn(SchedulerMode::MANUAL);
    const auto child =
        std::make_shared<StallingHost>([scheduler] { scheduler->advanceTime(std::chrono::milliseconds(300)); });
    const auto parent = std::make_shared<StallingHost>([] {}, std::map<std::string, std::function<void()>>{}, child);
    start(CHILD_SENDS_ITS_PARENT, scheduler, parent);

    ASSERT_TRUE(told(*parent, 2)) << "the parent was not told both of its child's sends";
    EXPECT_EQ(parent->taken(), (std::vector<std::string>{"after", "ping"}))
        << "a send to another session that came due while its sender's turn ran is delivered by the sender's "
           "next turn";
}

// While the turn runs, after the stall has released `due` and before the turn ends,
// the queue view lists it: held, with the moment it came due, 100ms, its id and where it
// goes (this session's external queue). Once the next turn has taken it, nothing held
// is listed.
TEST_F(ADelayIsCountedFromItsTurnTest, TheQueueViewListsASendHeldForTheNextTurn) {
    const auto scheduler = schedulerIn(SchedulerMode::MANUAL);
    std::vector<EventSnapshot> internal;
    std::vector<EventSnapshot> external;
    const auto host = std::make_shared<StallingHost>(
        [scheduler] { scheduler->advanceTime(std::chrono::milliseconds(300)); },
        std::map<std::string, std::function<void()>>{
            {"look", [this, &internal, &external] { raiser_->getEventQueues(internal, external); }}});
    start(DUE_IN_THE_TURN_LOOKED_AT, scheduler, host);

    const EventSnapshot *held = nullptr;
    for (const auto &entry : external) {
        if (entry.name == "due") {
            held = &entry;
        }
    }
    ASSERT_NE(held, nullptr) << "the queue view shown while the turn ran omits `due`, which will arrive";
    EXPECT_TRUE(held->held) << "`due` is not yet in the queue, and is marked held";
    EXPECT_EQ(held->dueAtUs, 100000) << "the moment it came due, in the clock's microseconds";
    EXPECT_EQ(held->sendid, "lease");
    EXPECT_EQ(held->heldTarget, "") << "it goes to this session's own external queue";
    for (const auto &entry : internal) {
        EXPECT_FALSE(entry.held) << entry.name;
    }

    EXPECT_EQ(host->taken(), (std::vector<std::string>{"due"})) << "the next turn took it";
    std::vector<EventSnapshot> internalAfter;
    std::vector<EventSnapshot> externalAfter;
    raiser_->getEventQueues(internalAfter, externalAfter);
    for (const auto &entry : externalAfter) {
        EXPECT_FALSE(entry.held) << entry.name << " is still listed held after the turn that took it";
    }
}

}  // namespace Tests
}  // namespace SCE
