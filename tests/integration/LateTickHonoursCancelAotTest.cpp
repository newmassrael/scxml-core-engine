// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// W3C SCXML 6.2 + 6.3: a `<cancel>` still lands when the host ticked late —
// C++ AOT path.
//
// The scheduler queue is ordered by (fireTime, sequence) and `tick()` drains
// it. Draining it to exhaustion before running a macrostep is the defect: a
// host that wakes after two fire times have passed holds both entries, and
// raising both onto the external queue makes the second undroppable before the
// first one's transitions have run. The `<cancel>` then executes against a
// queue the event has already left.
//
// The host below sleeps past BOTH fire times before its first tick, because
// that is the only condition under which the two dispatch orders differ. A host
// that wakes between them passes either way, which is why every existing suite
// was blind to this.
//
// Sibling of `LateTickHonoursCancelTest.cpp` (Interpreter channel).
//
// Fixture: integration_resources/late_tick_honours_cancel/late_tick_honours_cancel.scxml
//
// Regeneration: automatic at CMake build time via
// `sce_generate_static_integration_test(late_tick_honours_cancel ...)`
// under `${CMAKE_CURRENT_BINARY_DIR}/integration_static_generated/`.

#include "late_tick_honours_cancel_sm.h"
#include "scripting/ScriptEngineProvider.h"

#include "common/SceClock.h"

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <gtest/gtest.h>
#include <memory>
#include <stdexcept>
#include <thread>
#include <vector>

namespace SCE::Tests {
namespace {

using SM = SCE::Generated::late_tick_honours_cancel::late_tick_honours_cancel;

/// Past both `<send delay>`s in `waiting` (100 ms and 200 ms), with margin for
/// a loaded machine.
constexpr auto PAST_BOTH_DEADLINES = std::chrono::milliseconds(400);

std::unique_ptr<SM> started() {
    auto sm = std::make_unique<SM>();
    if constexpr (SM::PolicyType::NEEDS_SCRIPT_ENGINE) {
        sm->setScriptEngine(std::shared_ptr<::SCE::IScriptEngine>(&::SCE::ScriptEngineProvider::getScriptEngine(),
                                                                  [](::SCE::IScriptEngine *) {}));
    }
    EXPECT_EQ(sm->initialize(), std::nullopt);
    return sm;
}

}  // namespace

/// The fixture is only meaningful on a scheduler-driven machine, and the policy
/// is where a consumer reads that without running anything.
TEST(LateTickHonoursCancelAotTest, TheFixtureIsSchedulerDriven) {
    EXPECT_TRUE(SM::PolicyType::NEEDS_EVENT_SCHEDULER)
        << "the fixture arms two delayed `<send>`s; a policy that does not declare "
           "NEEDS_EVENT_SCHEDULER means the document lost them, and every assertion "
           "below would then be measuring the wrong machine";
}

/// The axis: one tick, taken after both deadlines passed, must still deliver
/// `poke` first and let `active`'s `<cancel sendid="s1">` drop `settle`.
TEST(LateTickHonoursCancelAotTest, ACancelSurvivesATickThatArrivesAfterBothDeadlines) {
    auto sm = started();
    ASSERT_EQ(sm->getCurrentState(), SM::State::Waiting) << "the machine should be waiting on its two delayed sends";

    std::this_thread::sleep_for(PAST_BOTH_DEADLINES);
    sm->tick();

    EXPECT_NE(sm->terminalState(), SM::State::CancelLost)
        << "`settle` was delivered even though `active`'s `<cancel sendid=\"s1\">` ran "
           "first. Both entries were past due when this tick started, so the scheduler "
           "drain raised them together and the cancel found nothing left to drop. W3C "
           "SCXML 6.3 cancels a send that has not been dispatched — dispatch is one "
           "entry per macrostep, not one queue-flush per tick";

    // The verdict is itself scheduler-driven, so a channel whose tick loop
    // stopped working fails here rather than passing by never moving.
    const bool completed = sm->runUntilCompletion(std::chrono::seconds(2));
    EXPECT_TRUE(completed) << "the machine did not complete after the cancel";
    EXPECT_EQ(sm->terminalState(), SM::State::Pass) << "the machine did not reach `pass` after the cancel";
}

/// A host that wakes between the two deadlines is the easy case, and it must
/// keep working — the fix is about the late wake-up, not about changing what a
/// punctual one does.
TEST(LateTickHonoursCancelAotTest, APunctualHostReachesTheSameVerdict) {
    auto sm = started();
    const bool completed = sm->runUntilCompletion(std::chrono::seconds(2), std::chrono::milliseconds(10));
    EXPECT_TRUE(completed) << "a 10 ms poll loop did not complete the machine";
    EXPECT_EQ(sm->terminalState(), SM::State::Pass)
        << "a 10 ms poll interval, which wakes between the 100 ms and 200 ms deadlines, "
           "must reach `pass`";
}

/// The deadline the host would have to guess is one the engine can state.
/// `runUntilCompletion` uses it, so an interval far coarser than the document's
/// delays no longer decides the outcome.
TEST(LateTickHonoursCancelAotTest, TheEngineSaysWhenItIsNextDue) {
    auto sm = started();

    const auto due = sm->timeUntilNextScheduled();
    ASSERT_TRUE(due.has_value()) << "two delayed sends are armed, so a deadline is owed";
    EXPECT_LE(due->count(), 100) << "the nearer of the two armed sends is 100 ms out; the engine answered "
                                 << due->count() << " ms, which would send a host past the earlier deadline";
    // The lower bound is the half that catches an answer of "due now", which
    // reads as a working query and costs the caller a spin that never sleeps.
    EXPECT_GT(due->count(), 0) << "the nearer send is 100 ms out and nothing is due yet, but the engine "
                                  "answered 0 ms. A host sleeping on that answer does not sleep at all";

    // A poll interval coarser than either delay: with the deadline in hand this
    // is a ceiling on the wait, not the wait itself.
    const auto startedAt = std::chrono::steady_clock::now();
    const bool completed = sm->runUntilCompletion(std::chrono::seconds(3), std::chrono::milliseconds(500));
    const auto took =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now() - startedAt);
    EXPECT_TRUE(completed) << "the machine did not complete within 3 s";
    EXPECT_EQ(sm->terminalState(), SM::State::Pass)
        << "a 500 ms poll interval decided the verdict — the wait must be shortened to "
           "the scheduler's own next deadline, or a coarse interval silently steps over "
           "the deadlines the document distinguishes between";
    // Correctness is not the whole of it: the document's own deadlines are
    // 100 ms + 100 ms, so an engine that sleeps the caller's interval regardless
    // finishes no sooner than 1 s. Timeliness is what the deadline query buys
    // once the dispatch order has made the verdict safe either way.
    EXPECT_LT(took.count(), 450) << "the machine's own deadlines total 200 ms, and it took " << took.count()
                                 << " ms — the poll interval was slept in full rather than shortened to the "
                                    "next deadline, so every delayed event lands as late as the caller's guess";

    EXPECT_FALSE(sm->timeUntilNextScheduled().has_value())
        << "nothing is scheduled once the machine is finished, so no wake-up is owed";
}

// ═══════════════════════════════════════════════════════════════════════════
// §scxml-6.2.2 — the clock the deadlines are measured from
//
// Everything above drives the machine on the wall clock, which is what a
// production host does and what the push runs. It is also why this document
// reached a push before it reached a test: the two `<send delay>`s in
// `waiting` were armed against two separate readings, so a host descheduled
// between them by more than the 100 ms separating their delays got the later
// send's deadline first. The cases below take the clock away from the machine
// the suite runs on and hand it to the test, so the verdict is about the
// engine.
// ═══════════════════════════════════════════════════════════════════════════

namespace {

/// A clock that jumps forward on every reading.
///
/// This is what a descheduled host looks like from inside the engine: two
/// readings taken for what the document calls one instant come back different.
/// A real one does it unpredictably and only under load, which is why the
/// defect it exposes reached a push before it reached a test; this one does it
/// on every reading, so the cases below are a verdict about the engine rather
/// than about the machine the suite runs on.
class SteppingClock : public ::SCE::ISceClock {
public:
    explicit SteppingClock(uint64_t stepMs) : stepUs_(stepMs * 1000) {}

    uint64_t elapsedUs() const override {
        ++readings_;
        nowUs_ += stepUs_;
        return nowUs_;
    }

    int readings() const {
        return readings_;
    }

private:
    uint64_t stepUs_;
    mutable uint64_t nowUs_ = 0;
    mutable int readings_ = 0;
};

std::unique_ptr<SM> startedOn(const std::shared_ptr<::SCE::ISceClock> &clock) {
    auto sm = std::make_unique<SM>();
    if constexpr (SM::PolicyType::NEEDS_SCRIPT_ENGINE) {
        sm->setScriptEngine(std::shared_ptr<::SCE::IScriptEngine>(&::SCE::ScriptEngineProvider::getScriptEngine(),
                                                                  [](::SCE::IScriptEngine *) {}));
    }
    sm->setClock(clock);
    EXPECT_EQ(sm->initialize(), std::nullopt);
    return sm;
}

}  // namespace

/// The axis of this round: a host descheduled between the fixture's two
/// `<send delay>`s must not change which of them fires first.
///
/// Swept rather than pinned to one value. The threshold is arithmetic — the
/// stall has to reach the 100 ms separating the two delays before the later
/// deadline can overtake the earlier one — and a case pinned at one stall would
/// pass for a fix that moved the threshold instead of removing it. Measured on
/// the pre-latch engine: 1, 50 and 99 pass, and 100 is the first failure.
TEST(LateTickHonoursCancelAotTest, AHostDescheduledBetweenTwoSendsKeepsTheirOrder) {
    for (uint64_t stallMs : {1U, 50U, 99U, 100U, 101U, 150U, 1000U}) {
        auto sm = startedOn(std::make_shared<SteppingClock>(stallMs));

        ASSERT_NE(sm->terminalState(), SM::State::CancelLost)
            << "a host stalled " << stallMs
            << " ms between the two `<send delay>`s of one `<onentry>` reordered them: "
               "`settle` (200 ms) came due before `poke` (100 ms) because each send took "
               "its own reading. §scxml-6.2.2 makes a delay the wait the DOCUMENT asks "
               "for, and the time the host spent descheduled is not part of it";

        // One tick is one reading, so time moves `stallMs` per tick and the
        // smallest stall in the sweep needs a few hundred of them to cross the
        // document's 200 ms of deadlines.
        for (int i = 0; i < 4096 && !sm->isInFinalState(); ++i) {
            sm->tick();
        }
        ASSERT_EQ(sm->terminalState(), SM::State::Pass)
            << "with a " << stallMs
            << " ms stall per clock reading the machine did not reach `pass`; the "
               "document's `<cancel sendid=\"s1\">` must still drop `settle`";
    }
}

/// A tick dispatches what was due when the host called it — not what its own
/// slowness made due while it ran.
///
/// Counted rather than inferred: the stall here (150 ms) is larger than every
/// delay in the document, so an engine re-reading per pass would run the whole
/// machine inside one tick.
TEST(LateTickHonoursCancelAotTest, ATickReadsTheClockOnceHoweverMuchItDoes) {
    auto clock = std::make_shared<SteppingClock>(150);
    auto sm = startedOn(clock);
    ASSERT_EQ(clock->readings(), 1) << "initialize() is one turn and must take one reading; it took "
                                    << clock->readings();

    sm->tick();
    EXPECT_EQ(clock->readings(), 2) << "tick() is one turn and must take one reading; the run has taken "
                                    << clock->readings()
                                    << " in total. A tick that re-reads the clock while it works extends its "
                                       "own window and dispatches entries the host has not yet reached";
}

/// The host-owned clock: the same generated machine, driven by
/// `advanceTimeMs`, reaches its verdict on the test's schedule.
///
/// This is the contract the Python channel has had all along (`advance_time` /
/// `now_ms`). A machine driven this way has no dependency on the load of the
/// build machine at all — and unlike `GameLoopTimer`, which gives a host
/// logical time in a queue of its own, it reaches the `<send delay>`s the
/// DOCUMENT wrote, because those are armed through the engine's own scheduler.
TEST(LateTickHonoursCancelAotTest, AManualClockDrivesTheMachineToTheSameVerdict) {
    auto sm = startedOn(std::make_shared<::SCE::ManualClock>(0));
    ASSERT_EQ(sm->getCurrentState(), SM::State::Waiting)
        << "nothing is due at t=0, so the machine waits on its two delayed sends";

    // Past both deadlines in one move — the late wake-up the fixture is about.
    sm->advanceTimeMs(400);
    EXPECT_NE(sm->terminalState(), SM::State::CancelLost)
        << "a single 400 ms advance stepped over both deadlines; `poke` must still be "
           "dispatched first so `active`'s `<cancel sendid=\"s1\">` can drop `settle`";

    sm->advanceTimeMs(100);
    EXPECT_EQ(sm->terminalState(), SM::State::Pass)
        << "`finish` is armed for 100 ms after `active` is entered, so the machine "
           "should be done";
    EXPECT_EQ(sm->nowMs(), 500u) << "the host moved this clock 400 + 100 ms and nothing else may move it";
    EXPECT_EQ(sm->nowUs(), 500000u) << "500 ms is 500000 of the microseconds the clock counts";
}

/// docs/adr/0134: the scheduler holds a deadline to its microsecond. `poke` is
/// due 100 ms after the start: a microsecond before it nothing is due and the
/// wait left is that one microsecond (a whole millisecond to a host that sleeps
/// in them, rounded up so it wakes no earlier), and the microsecond after it
/// delivers `poke`.
TEST(LateTickHonoursCancelAotTest, ADeadlineIsHeldToItsMicrosecond) {
    auto sm = startedOn(std::make_shared<::SCE::ManualClock>(0));

    sm->advanceTimeUs(99999);
    EXPECT_EQ(sm->getCurrentState(), SM::State::Waiting)
        << "`poke` is due at 100000 us and was delivered at 99999: the deadline was rounded down";
    const auto waitUs = sm->timeUntilNextScheduledUs();
    ASSERT_TRUE(waitUs.has_value());
    EXPECT_EQ(waitUs->count(), 1) << "one microsecond is left before `poke`";
    const auto waitMs = sm->timeUntilNextScheduled();
    ASSERT_TRUE(waitMs.has_value());
    EXPECT_EQ(waitMs->count(), 1) << "a host that sleeps in milliseconds is told the next whole one, not none";
    EXPECT_EQ(sm->nowUs(), 99999u);
    EXPECT_EQ(sm->nowMs(), 99u) << "the millisecond reading is the clock's whole milliseconds";

    sm->advanceTimeUs(1);
    EXPECT_EQ(sm->getCurrentState(), SM::State::Active)
        << "`poke` is due at 100000 us, and the clock reached it without delivering it";
}

/// Determinism is the point, so it is asserted as such: the same call sequence
/// twice, and the intermediate states compared rather than only the verdict.
///
/// The wall-clock cases above cannot make this assertion — they would be
/// re-measuring the load on the build machine, which is exactly the dependency
/// this seam removes.
TEST(LateTickHonoursCancelAotTest, AManualClockRunRepeatsExactly) {
    auto trace = []() {
        auto sm = startedOn(std::make_shared<::SCE::ManualClock>(0));
        // A run that has ended is recorded by the top-level final it ended in
        // (Appendix D exitInterpreter leaves no configuration to read).
        const auto where = [&sm]() { return sm->terminalState().value_or(sm->getCurrentState()); };
        std::vector<typename SM::State> seen{where()};
        for (int i = 0; i < 6; ++i) {
            sm->advanceTimeMs(100);
            seen.push_back(where());
        }
        return seen;
    };

    const auto first = trace();
    const auto second = trace();
    ASSERT_EQ(first, second) << "two identical sequences of advanceTimeMs produced different traces; a "
                                "host-owned clock that is not reproducible is not host-owned";
    EXPECT_NE(std::find(first.begin(), first.end(), SM::State::Pass), first.end()) << "the trace never reached `pass`";
    EXPECT_EQ(std::find(first.begin(), first.end(), SM::State::CancelLost), first.end())
        << "the trace reached `cancelLost`";
}

/// One generated artifact, two kinds of host: the same class runs on the wall
/// clock and on host-owned time and lands in the same configuration.
TEST(LateTickHonoursCancelAotTest, OneGeneratedMachineServesBothKindsOfHost) {
    auto wall = started();
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(2);
    while (!wall->isInFinalState() && std::chrono::steady_clock::now() < deadline) {
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
        wall->tick();
    }

    auto hostOwned = startedOn(std::make_shared<::SCE::ManualClock>(0));
    for (int i = 0; i < 8 && !hostOwned->isInFinalState(); ++i) {
        hostOwned->advanceTimeMs(100);
    }

    EXPECT_EQ(wall->terminalState(), hostOwned->terminalState())
        << "the same generated machine ended in different final states on the wall "
           "clock and on a host-owned clock";
    EXPECT_EQ(hostOwned->terminalState(), SM::State::Pass) << "both hosts should reach `pass`";
}

/// `advanceTimeMs` on a clock the host does not own is a programming error, not
/// a no-op: the caller believes it owns time and it does not, so the events it
/// is waiting for would arrive on a schedule it did not choose.
TEST(LateTickHonoursCancelAotTest, AdvanceTimeMsRefusesAClockTheHostDoesNotOwn) {
    auto sm = started();
    EXPECT_THROW(sm->advanceTimeMs(100), std::logic_error)
        << "advanceTimeMs on the monotonic default returned quietly; a host that "
           "believes it owns time and does not must be told";
}

/// The clock is installed before the machine arms anything against it. Swapping
/// it afterwards would leave the scheduler holding deadlines computed from two
/// incomparable time bases — `waiting`'s `<onentry>` has already armed both
/// sends by the time `initialize()` returns.
TEST(LateTickHonoursCancelAotTest, TheClockCannotBeSwappedAfterTheMachineArmedItsDeadlines) {
    auto sm = started();
    EXPECT_THROW(sm->setClock(std::make_shared<::SCE::ManualClock>(0)), std::logic_error)
        << "setClock after initialize() was accepted; the queue would then hold "
           "deadlines from two clocks that do not compare";
}

/// A host on the wall clock still gets an absolute reading, so it can correlate
/// the engine's deadlines with its own log.
TEST(LateTickHonoursCancelAotTest, NowMsAnswersOnEveryKindOfClock) {
    auto wall = started();
    const uint64_t a = wall->nowMs();
    std::this_thread::sleep_for(std::chrono::milliseconds(20));
    EXPECT_GE(wall->nowMs(), a) << "the wall clock went backwards between two readings";

    auto manual = startedOn(std::make_shared<::SCE::ManualClock>(7500));
    EXPECT_EQ(manual->nowUs(), 7500u) << "a manual clock reads exactly what the host set, and initialize() must "
                                         "not have moved it";
    EXPECT_EQ(manual->nowMs(), 7u) << "the millisecond reading is the clock's whole milliseconds, rounded down";
}

}  // namespace SCE::Tests
