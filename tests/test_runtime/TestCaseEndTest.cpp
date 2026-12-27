// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// How a run of a test case ends otherwise than by its test case
// (docs/SCE_TEST_PROFILE.md §12.4; docs/adr/0247, D6): by the stop its caller
// raises, or by a failure of the test system, which its system adapter states;
// and what the run asks its adapter, in which order, the close last. The twins
// are the Rust runtime's, modules `the_stop` and `the_test_system` of
// backends/rust/runtime/tests/a_test_case_runs_as_the_test_profile_says.rs.

#include <gtest/gtest.h>

#include <algorithm>
#include <chrono>
#include <cstddef>
#include <functional>
#include <future>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include "ScriptedComponents.h"
#include "test/Failure.h"
#include "test/Stop.h"
#include "test/TestCaseRun.h"

namespace {

using SCE::Test::Clock;
using SCE::Test::ComponentContext;
using SCE::Test::ComponentMachine;
using SCE::Test::Configuration;
using SCE::Test::Crossing;
using SCE::Test::Duration;
using SCE::Test::FailedRun;
using SCE::Test::Instant;
using SCE::Test::LogKind;
using SCE::Test::Stop;
using SCE::Test::StoppedRun;
using SCE::Test::TestCaseEnd;
using SCE::Test::TestCaseResult;
using SCE::Test::TestCaseRun;
using SCE::Test::TestSystemFailure;
using SCE::Test::Verdict;

using ScriptedComponents::askingTheSut;
using ScriptedComponents::asksTheSut;
using ScriptedComponents::idle;
using ScriptedComponents::kinds;
using ScriptedComponents::Machines;
using ScriptedComponents::mapped;
using ScriptedComponents::message;
using ScriptedComponents::mtcAndEcho;
using ScriptedComponents::Scripted;
using ScriptedComponents::SECOND;
using ScriptedComponents::TraceAdapter;

using Inputs = std::vector<std::pair<std::string, Crossing>>;
using Names = std::vector<std::string>;

/// Long past what any step here takes: a wait that ends by it has hung.
constexpr std::chrono::seconds HUNG{30};

/// The run a stop ended; the test fails where it ended otherwise, and none is
/// answered then.
std::optional<StoppedRun> stopped(const TestCaseEnd &end) {
    if (const StoppedRun *run = end.stopped()) {
        return *run;
    }
    ADD_FAILURE() << (end.failed() ? "the test system failed: " + end.failed()->failure.text()
                                   : std::string("the test case ended"));
    return std::nullopt;
}

/// The run the test system failed in; the test fails where it ended otherwise,
/// and none is answered then.
std::optional<FailedRun> failed(const TestCaseEnd &end) {
    if (const FailedRun *run = end.failed()) {
        return *run;
    }
    ADD_FAILURE() << (end.stopped() ? "the run was stopped" : "the test case ended");
    return std::nullopt;
}

// ── The stop of a run from outside (§12.4) ──────────────────────────
//
// It ends the run with what was written and no verdict, and never in the place
// of an end of the test case.

/// The system under test on a real clock, which never answers: it says that it
/// waits for an input, and until when, waits until the stop wakes it, and then
/// says that none is pending.
class WaitsForAnInput : public TraceAdapter {
public:
    WaitsForAnInput(Stop stop, std::promise<std::optional<Instant>> &waits) : stop_(std::move(stop)), waits_(waits) {}

    Clock start() override {
        return Clock::real(0);
    }

    std::optional<Instant> nextInput(std::optional<Instant> until) override {
        std::promise<void> wakes;
        std::future<void> woken = wakes.get_future();
        const SCE::Test::StopCallback call = stop_.onStop([&wakes] { wakes.set_value(); });
        waits_.set_value(until);
        EXPECT_EQ(woken.wait_for(HUNG), std::future_status::ready) << "the stop wakes the wait";
        return std::nullopt;
    }

    Inputs takeInputsDue(Instant) override {
        EXPECT_FALSE(stop_.isStopped()) << "the run went on after its stop";
        return {};
    }

private:
    Stop stop_;
    std::promise<std::optional<Instant>> &waits_;
};

/// The system under test that never answers, and whose stop is raised while it is
/// asked what is due at the first instant past the start: it then hands the run
/// `answer`.
class StopsAsItIsAsked : public TraceAdapter {
public:
    StopsAsItIsAsked(Stop stop, Inputs answer) : stop_(std::move(stop)), answer_(std::move(answer)) {}

    Inputs takeInputsDue(Instant now) override {
        EXPECT_FALSE(stop_.isStopped()) << "the run went on after its stop";
        if (now == 0) {
            return {};
        }
        stop_.stop();
        return std::move(answer_);
    }

private:
    Stop stop_;
    Inputs answer_;
};

/// A stop raised from another thread while the adapter waits for an input, which
/// wakes it. The adapter's "none" is not taken for a system that will never
/// answer: with no timer running that is an error, and so is the guard it would
/// move the clock to.
TEST(TheStop, RaisedFromAnotherThreadEndsAWaitForAnInput) {
    for (const std::optional<Duration> guard : {std::optional<Duration>(), std::optional<Duration>(5 * SECOND)}) {
        Machines machines;
        machines.types["Asker"] = {[](ComponentContext &context, Scripted &) { context.send("p", message("ping")); },
                                   idle()};
        const Stop stop;
        std::promise<std::optional<Instant>> waits;
        std::future<std::optional<Instant>> waited = waits.get_future();
        WaitsForAnInput adapter(stop, waits);
        TestCaseRun testCase(mapped("Asker"), machines.factory(), adapter, guard);
        auto until = std::async(std::launch::async, [&waited, &stop] {
            const std::optional<Instant> told = waited.get();
            stop.stop();
            return told;
        });
        const auto run = stopped(testCase.runUnlessStopped(stop));
        EXPECT_EQ(until.get(), guard) << "the adapter is told how long to wait";
        ASSERT_TRUE(run.has_value());
        EXPECT_EQ(kinds(run->records), (Names{"test-case-started", "component-created", "message-sent"}));
        EXPECT_EQ(run->stoppedAt, 0) << "the clock did not move";
    }
}

/// A stop raised before the adapter has answered what is due at the instant of a
/// timer. The timer does not time out on that answer, which would end the test
/// case with `fail`, and an input the answer holds is not used either.
TEST(TheStop, RaisedAsTheInputsDueAreAskedForTimesNoTimerOut) {
    for (const bool answers : {false, true}) {
        const Stop stop;
        Inputs answer;
        if (answers) {
            answer.emplace_back("sut", message("pong"));
        }
        StopsAsItIsAsked adapter(stop, std::move(answer));
        const auto run =
            stopped(TestCaseRun(askingTheSut(), asksTheSut().factory(), adapter, std::nullopt).runUnlessStopped(stop));
        ASSERT_TRUE(run.has_value());
        EXPECT_EQ(kinds(run->records),
                  (Names{"test-case-started", "component-created", "message-sent", "timer-started"}));
        EXPECT_EQ(run->stoppedAt, SECOND) << "the instant it was asked for";
    }
}

/// A stop raised in the macrostep the MTC terminates in, before the run looks for
/// it, changes nothing: the test case ended.
TEST(TheStop, RaisedAsTheTestCaseEndsLeavesTheVerdict) {
    const Stop stop;
    Machines machines;
    machines.types["Asker"] = {[&stop](ComponentContext &context, Scripted &self) {
                                   context.setverdict(Verdict::Pass, "");
                                   stop.stop();
                                   self.end();
                               },
                               idle()};
    TraceAdapter adapter;
    const TestCaseEnd end =
        TestCaseRun(mapped("Asker"), machines.factory(), adapter, std::nullopt).runUnlessStopped(stop);
    ASSERT_NE(end.result(), nullptr);
    EXPECT_EQ(end.result()->verdict, Verdict::Pass);
    EXPECT_EQ(kinds(end.result()->records).back(), "test-case-ended");
}

/// A stop raised while the MTC starts is seen before the first round: the start is
/// completed, and the adapter is never asked for an input.
TEST(TheStop, RaisedInTheStartIsSeenBeforeTheFirstRound) {
    const Stop stop;
    Machines machines;
    machines.types["Asker"] = {[&stop](ComponentContext &context, Scripted &) {
                                   stop.stop();
                                   context.send("p", message("ping"));
                               },
                               idle()};
    StopsAsItIsAsked adapter(stop, {});
    const auto run =
        stopped(TestCaseRun(mapped("Asker"), machines.factory(), adapter, std::nullopt).runUnlessStopped(stop));
    ASSERT_TRUE(run.has_value());
    EXPECT_EQ(kinds(run->records), (Names{"test-case-started", "component-created", "message-sent"}));
}

/// A run handed a stop that is already raised does nothing: no component is
/// created, so nothing is sent to the system under test, and nothing is written.
TEST(TheStop, RaisedBeforeTheRunStartsNothing) {
    const Stop stop;
    stop.stop();
    Machines machines;
    machines.types["Asker"] = {
        [](ComponentContext &, Scripted &) { ADD_FAILURE() << "the MTC started after the stop"; }, idle()};
    TraceAdapter adapter;
    const auto run =
        stopped(TestCaseRun(mapped("Asker"), machines.factory(), adapter, std::nullopt).runUnlessStopped(stop));
    ASSERT_TRUE(run.has_value());
    EXPECT_EQ(run->stoppedAt, 0);
    EXPECT_TRUE(run->log.empty());
    EXPECT_TRUE(run->records.empty());
}

/// A machine that writes to the log and sends as it is destroyed, through the
/// context it keeps, and says that it was destroyed.
class Leaving : public ComponentMachine {
public:
    Leaving(std::function<void()> onStart, bool ends, Names &left)
        : onStart_(std::move(onStart)), ends_(ends), left_(left) {}

    ~Leaving() override {
        if (context_ != nullptr) {
            context_->log("destroyed");
            context_->send(context_->name() == "mtc" ? "p" : "q", message("late"));
            left_.push_back(context_->name());
        }
    }

    void start(ComponentContext &context) override {
        context_ = &context;
        if (context.name() == "mtc") {
            context.create("echo");
            onStart_();
        }
    }

    void deliverSnapshot() override {}

    bool terminated() const override {
        return ends_ && context_ != nullptr && context_->name() == "mtc";
    }

private:
    std::function<void()> onStart_;
    bool ends_;
    Names &left_;
    ComponentContext *context_ = nullptr;
};

/// A run destroys its machines before it returns, however it ended. What they
/// write and send then reaches neither log and no adapter, and the removal of
/// the echo by the stop, which is no step of the test case (P10 did not come), is
/// in neither log.
TEST(TheStop, AndTheEndLetTheMachinesGoBeforeTheRunReturns) {
    // The MTC's `p` is mapped here, so that what it sends as it goes would reach
    // the adapter.
    Configuration configuration = mtcAndEcho();
    configuration.connections.clear();
    configuration.mappings = {{{"mtc", "p"}, "sut"}};
    for (const bool ends : {true, false}) {
        const Stop stop;
        Names left;
        const auto factory = [&stop, &left, ends](const std::string &) -> std::unique_ptr<ComponentMachine> {
            return std::make_unique<Leaving>(
                [&stop, ends] {
                    if (!ends) {
                        stop.stop();
                    }
                },
                ends, left);
        };
        TraceAdapter adapter;
        const TestCaseEnd end = TestCaseRun(configuration, factory, adapter, std::nullopt).runUnlessStopped(stop);
        std::sort(left.begin(), left.end());
        EXPECT_EQ(left, (Names{"echo", "mtc"}));
        EXPECT_TRUE(adapter.sent.empty()) << "the adapter was handed a message of a run that is over";
        std::vector<LogKind> lines;
        for (const auto &line : end.log()) {
            lines.push_back(line.kind);
        }
        if (ends) {
            ASSERT_NE(end.result(), nullptr);
            EXPECT_EQ(lines, (std::vector<LogKind>{LogKind::Start, LogKind::Create, LogKind::Kill}));
            continue;
        }
        const auto run = stopped(end);
        ASSERT_TRUE(run.has_value());
        EXPECT_EQ(kinds(run->records), (Names{"test-case-started", "component-created", "component-created"}));
        EXPECT_EQ(lines, (std::vector<LogKind>{LogKind::Start, LogKind::Create}));
    }
}

// ── The failures of the test system (§12.4; docs/adr/0247, D6) ──────
//
// A call the adapter cannot carry out ends the run with no verdict, whatever the
// test case had come to, and the adapter is closed last, however the run ended.

/// A call of an adapter, and how many of its name were asked before it.
struct Call {
    std::string name;
    std::ptrdiff_t before;
};

/// What an adapter that fails answers the call `call` with.
TestSystemFailure lost(const std::string &call) {
    return TestSystemFailure(SCE::Test::AdapterFailure::TestLinkUnavailable, "the link was gone at " + call).on("sut");
}

/// The system under test that plays a trace, notes each call it is asked, and
/// fails at those `fails` names.
class Failing : public TraceAdapter {
public:
    explicit Failing(std::vector<Call> fails) : TraceAdapter({{500, "sut", "pong"}}), fails_(std::move(fails)) {}

    Clock start() override {
        called("start");
        return TraceAdapter::start();
    }

    void send(const std::string &systemPort, const Crossing &crossing, Instant now) override {
        called("send");
        TraceAdapter::send(systemPort, crossing, now);
    }

    std::optional<Instant> nextInput(std::optional<Instant> until) override {
        called("nextInput");
        return TraceAdapter::nextInput(until);
    }

    Inputs takeInputsDue(Instant now) override {
        called("takeInputsDue");
        return TraceAdapter::takeInputsDue(now);
    }

    void close() override {
        called("close");
    }

    /// The calls it was asked, by name, in their order.
    Names calls;
    /// Raised with each failure, as by a caller who stops the run while the call
    /// is made.
    std::optional<Stop> raises;
    /// What it throws in the place of its failure.
    std::function<void()> throws;

private:
    void called(const std::string &call) {
        const auto before = std::count(calls.begin(), calls.end(), call);
        calls.push_back(call);
        const bool fails = std::any_of(fails_.begin(), fails_.end(),
                                       [&](const Call &fail) { return fail.name == call && fail.before == before; });
        if (!fails) {
            return;
        }
        if (raises) {
            raises->stop();
        }
        if (throws) {
            throws();
        }
        throw lost(call);
    }

    std::vector<Call> fails_;
};

/// The end of the run of an MTC that asks the system under test and passes on its
/// answer, which comes at 500, against `adapter`.
TestCaseEnd asking(Failing &adapter, const Stop &stop = Stop()) {
    return TestCaseRun(askingTheSut(), asksTheSut().factory(), adapter, std::nullopt).runUnlessStopped(stop);
}

/// Each call that is asked for something fails: the run ends there, with the
/// records written so far and the instant it stood at. A call is the last the
/// adapter is asked but for its close.
TEST(TheTestSystem, AFailureEndsTheRunWhereTheAdapterAnswered) {
    const Names started{"test-case-started", "component-created", "message-sent", "timer-started"};

    struct Case {
        Call fails;
        std::size_t asked;
        Names records;
        Instant at;
    };

    const std::vector<Case> cases{{{"start", 0}, 1, {}, 0},
                                  {{"takeInputsDue", 0}, 3, started, 0},
                                  {{"nextInput", 0}, 4, started, 0},
                                  {{"takeInputsDue", 1}, 5, started, 500}};
    for (const Case &at : cases) {
        Failing adapter({at.fails});
        const auto run = failed(asking(adapter));
        ASSERT_TRUE(run.has_value()) << at.fails.name;
        EXPECT_EQ(run->failure.text(), lost(at.fails.name).failure().text());
        EXPECT_EQ(run->failedAt, at.at) << at.fails.name;
        EXPECT_EQ(kinds(run->records), at.records) << at.fails.name;
        EXPECT_FALSE(run->closeFailure.has_value());
        ASSERT_EQ(adapter.calls.size(), at.asked + 1) << at.fails.name;
        EXPECT_EQ(adapter.calls[at.asked - 1], at.fails.name);
        EXPECT_EQ(adapter.calls[at.asked], "close");
    }
}

/// The machines of an MTC that sends three messages as it starts, passes and ends
/// there.
Machines sendsThree() {
    Machines machines;
    machines.types["Asker"] = {[](ComponentContext &context, Scripted &self) {
                                   for (const char *event : {"first", "second", "third"}) {
                                       context.send("p", message(event));
                                   }
                                   context.setverdict(Verdict::Pass, "");
                                   self.end();
                               },
                               idle()};
    return machines;
}

/// A send that fails is kept until the next boundary of a round: the macrostep
/// under way is completed, each message it sends has its record, and the adapter
/// is handed none after the one it failed to take. Its failure then outranks the
/// verdict the test case came to: it did not have the exchange the verdict is
/// about. So no `test-case-ended` is written.
TEST(TheTestSystem, AMessageWhoseSendFailedEndsTheRunAtTheNextBoundary) {
    for (std::ptrdiff_t nth = 0; nth < 3; ++nth) {
        Failing adapter({{"send", nth}});
        const auto run = failed(
            TestCaseRun(mapped("Asker"), sendsThree().factory(), adapter, std::nullopt).runUnlessStopped(Stop()));
        ASSERT_TRUE(run.has_value());
        EXPECT_EQ(run->failure.text(), lost("send").failure().text());
        EXPECT_EQ(kinds(run->records), (Names{"test-case-started", "component-created", "message-sent", "message-sent",
                                              "message-sent", "verdict-set", "component-done"}));
        Names expected{"start"};
        expected.insert(expected.end(), static_cast<std::size_t>(nth) + 1, "send");
        expected.emplace_back("close");
        EXPECT_EQ(adapter.calls, expected);
    }
}

/// The adapter is closed once and last, however the run ended: where the test case
/// ended, and where a stop was raised before it started, which asks the adapter
/// nothing else.
TEST(TheTestSystem, TheAdapterIsClosedLastHoweverTheRunEnded) {
    Failing ends({});
    const TestCaseEnd end = asking(ends);
    ASSERT_NE(end.result(), nullptr);
    EXPECT_EQ(end.result()->verdict, Verdict::Pass);
    EXPECT_EQ(ends.calls, (Names{"start", "send", "takeInputsDue", "nextInput", "takeInputsDue", "close"}));

    Failing stops({});
    const Stop stop;
    stop.stop();
    EXPECT_TRUE(stopped(asking(stops, stop)).has_value());
    EXPECT_EQ(stops.calls, Names{"close"});
}

/// A failure of the close outranks the verdict the test case came to, which its
/// last record alone still says; and it outranks a stop.
TEST(TheTestSystem, AFailureOfTheCloseOutranksAVerdictAndAStop) {
    Failing ends({{"close", 0}});
    const auto ended = failed(asking(ends));
    ASSERT_TRUE(ended.has_value());
    EXPECT_EQ(ended->failure.text(), lost("close").failure().text());
    EXPECT_EQ(ended->failedAt, 500);
    EXPECT_EQ(kinds(ended->records).back(), "test-case-ended");
    EXPECT_FALSE(ended->closeFailure.has_value());

    Failing stops({{"close", 0}});
    const Stop stop;
    stop.stop();
    const auto stoppedRun = failed(asking(stops, stop));
    ASSERT_TRUE(stoppedRun.has_value());
    EXPECT_EQ(stoppedRun->failure.text(), lost("close").failure().text());
    EXPECT_TRUE(stoppedRun->records.empty());
}

/// Where the run had failed already, the first failure stands, and what the close
/// answered stands beside it. `run` throws the whole of it.
TEST(TheTestSystem, ACloseThatFailsAfterAFailureLeavesTheFirst) {
    Failing adapter({{"send", 0}, {"close", 0}});
    TestCaseRun run(askingTheSut(), asksTheSut().factory(), adapter, std::nullopt);
    try {
        (void)run.run();
        ADD_FAILURE() << "a run the test system failed in has no result";
    } catch (const SCE::Test::RunFailed &thrown) {
        EXPECT_STREQ(thrown.what(), "test-link-unavailable: system port 'sut': the link was gone at send");
        EXPECT_EQ(thrown.run().failure.text(), thrown.what());
        ASSERT_TRUE(thrown.run().closeFailure.has_value());
        EXPECT_EQ(thrown.run().closeFailure->text(), lost("close").failure().text());
    }
}

/// The run asks for the stop before it looks at an answer, a failure among them: an
/// adapter that a stop woke may answer anything. The failure of a send came before
/// the stop, and stands.
TEST(TheTestSystem, AStopStandsBeforeTheFailureThatWasAnsweredWithIt) {
    for (const char *call : {"start", "nextInput", "takeInputsDue"}) {
        const Stop stop;
        Failing adapter({{call, 0}});
        adapter.raises = stop;
        EXPECT_TRUE(stopped(asking(adapter, stop)).has_value()) << call;
    }
    const Stop stop;
    Failing adapter({{"send", 0}});
    adapter.raises = stop;
    const auto run = failed(asking(adapter, stop));
    ASSERT_TRUE(run.has_value());
    EXPECT_EQ(run->failure.text(), lost("send").failure().text());
}

/// An exception that is no failure of the test system is a defect of the adapter:
/// it leaves the run by its caller, whichever call it came from, and the adapter
/// is not closed. One of a send, which a component's machine makes, is not seen by
/// the machine, whose macrostep completes, and hands the adapter nothing more.
TEST(TheTestSystem, AnExceptionThatIsNoFailureLeavesTheRunByItsCaller) {
    for (const char *call : {"start", "nextInput", "takeInputsDue"}) {
        Failing adapter({{call, 0}});
        adapter.throws = [] { throw std::out_of_range("a defect of the adapter"); };
        EXPECT_THROW((void)asking(adapter), std::out_of_range) << call;
        EXPECT_EQ(adapter.calls.back(), call) << "the adapter was asked for more";
    }
    Failing adapter({{"send", 0}});
    adapter.throws = [] { throw std::out_of_range("a defect of the adapter"); };
    TestCaseRun run(mapped("Asker"), sendsThree().factory(), adapter, std::nullopt);
    EXPECT_THROW((void)run.runUnlessStopped(Stop()), std::out_of_range);
    EXPECT_EQ(adapter.calls, (Names{"start", "send"}));
}

/// A run an exception left lets its machines go as one that ended does: what they
/// write and send as they are destroyed finds the run still whole and reaches no
/// adapter.
TEST(TheTestSystem, AnExceptionThatLeavesTheRunLetsItsMachinesGo) {
    Configuration configuration = mtcAndEcho();
    configuration.connections.clear();
    configuration.mappings = {{{"mtc", "p"}, "sut"}};
    Names left;
    const auto factory = [&left](const std::string &) -> std::unique_ptr<ComponentMachine> {
        return std::make_unique<Leaving>([] {}, false, left);
    };
    Failing adapter({{"takeInputsDue", 0}});
    adapter.throws = [] { throw std::out_of_range("a defect of the adapter"); };
    EXPECT_THROW((void)TestCaseRun(configuration, factory, adapter, std::nullopt).run(), std::out_of_range);
    std::sort(left.begin(), left.end());
    EXPECT_EQ(left, (Names{"echo", "mtc"}));
    EXPECT_EQ(adapter.calls, (Names{"start", "takeInputsDue"}));
}

/// A run is made once: a second would start on the entities of the first and with
/// an adapter that was closed.
TEST(TheTestSystem, ARunIsMadeOnce) {
    Failing adapter({});
    TestCaseRun run(askingTheSut(), asksTheSut().factory(), adapter, std::nullopt);
    EXPECT_EQ(run.run().verdict, Verdict::Pass);
    const std::size_t asked = adapter.calls.size();
    EXPECT_THROW((void)run.run(), std::logic_error);
    EXPECT_EQ(adapter.calls.size(), asked) << "the second run asks the adapter nothing";
}

/// The system under test on a clock of its own: it notes the `until` of each wait
/// and answers with the next of `answers`, and hands over an input for each instant
/// it answered.
class Answering : public TraceAdapter {
public:
    explicit Answering(std::vector<std::optional<Instant>> answers) : answers_(std::move(answers)) {}

    Clock start() override {
        return Clock::real(0);
    }

    std::optional<Instant> nextInput(std::optional<Instant> until) override {
        const std::optional<Instant> at = answers_.at(untils.size());
        untils.push_back(until);
        if (at) {
            arrived_.emplace_back("sut", message("pong"));
        }
        return at;
    }

    Inputs takeInputsDue(Instant) override {
        return std::exchange(arrived_, {});
    }

    std::vector<std::optional<Instant>> untils;

private:
    std::vector<std::optional<Instant>> answers_;
    Inputs arrived_;
};

/// The adapter is told the instant of the next timer expiry or of the guard,
/// whichever is first, and none where neither runs. Where it answers that nothing
/// arrived, that instant has come: the timer times out. An input it read late,
/// whose instant has passed, is taken at `NOW`, which does not go back.
TEST(TheTestSystem, AWaitIsToldUntilWhenAndALateInputIsTakenAtNow) {
    using Untils = std::vector<std::optional<Instant>>;
    Machines machines;
    machines.types["Asker"] = {[](ComponentContext &context, Scripted &) {
                                   context.startTimer("long", 700);
                                   context.startTimer("short", 10);
                               },
                               [](ComponentContext &context, Scripted &self) {
                                   if (context.timedOut("short")) {
                                       context.timeout("short");
                                   } else if (context.snapshotOf("p") != nullptr) {
                                       context.receive("p");
                                       context.setverdict(Verdict::Pass, "");
                                   } else if (context.timedOut("long")) {
                                       context.timeout("long");
                                       self.end();
                                   }
                               }};
    Configuration configuration = mapped("Asker");
    configuration.timersOfType = {{"Asker", {"long", "short"}}};
    for (const auto &[guard, last] :
         std::vector<std::pair<std::optional<Duration>, Instant>>{{std::nullopt, 700}, {Duration{400}, 400}}) {
        Answering adapter({std::nullopt, Instant{8}, std::nullopt});
        const TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, guard).run();
        EXPECT_EQ(adapter.untils, (Untils{Instant{10}, last, last}));
        EXPECT_EQ(result.endedAt, last);
        std::vector<Instant> detected;
        for (const auto &record : result.records) {
            if (SCE::Test::testLogKind(record.event) == std::string("message-detected")) {
                detected.push_back(record.at);
            }
        }
        EXPECT_EQ(detected, std::vector<Instant>{10}) << "it arrived at 8 and is taken at NOW";
    }
    Machines waiting;
    waiting.types["Waiter"] = {idle(), idle()};
    Answering adapter({std::nullopt});
    const TestCaseResult result = TestCaseRun(mapped("Waiter"), waiting.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(adapter.untils, Untils{std::nullopt});
    EXPECT_EQ(result.verdict, Verdict::Error) << "nothing will come any more";
}

}  // namespace
