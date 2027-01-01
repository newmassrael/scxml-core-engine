// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The test profile's runtime (docs/SCE_TEST_PROFILE.md §12.2), held to the
// rules of §2 to §5 with components written here by hand, before any machine
// is generated (ScriptedComponents.h). How a run ends otherwise than by its
// test case is in TestCaseEndTest.cpp. The runner of a suite (test/Suite.h) is
// held to P11 over test cases made of the same components.

#include <gtest/gtest.h>

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "ScriptedComponents.h"
#include "saved/SavedJson.h"
#include "saved/SavedValues.h"
#include "test/Canonical.h"
#include "test/Failure.h"
#include "test/ModuleParameters.h"
#include "test/Refusal.h"
#include "test/Suite.h"
#include "test/SystemAdapter.h"
#include "test/TestCaseRun.h"
#include "test/Trace.h"

namespace {

using SCE::Test::ComponentContext;
using SCE::Test::ComponentMachine;
using SCE::Test::Configuration;
using SCE::Test::Crossing;
using SCE::Test::EncodedMessage;
using SCE::Test::ErrorCause;
using SCE::Test::Instant;
using SCE::Test::LogKind;
using SCE::Test::Message;
using SCE::Test::Port;
using SCE::Test::SystemAdapter;
using SCE::Test::TestCaseResult;
using SCE::Test::TestCaseRun;
using SCE::Test::Timer;
using SCE::Test::TimerStatus;
using SCE::Test::Verdict;

using ScriptedComponents::endsWith;
using ScriptedComponents::lone;
using ScriptedComponents::Machines;
using ScriptedComponents::mapped;
using ScriptedComponents::message;
using ScriptedComponents::mtcAndEcho;
using ScriptedComponents::repliesInTime;
using ScriptedComponents::Scripted;
using ScriptedComponents::SECOND;
using ScriptedComponents::TraceAdapter;

/// Whether the run's log has a line of @p kind by @p component.
bool logged(const TestCaseResult &result, const std::string &component, LogKind kind) {
    for (const auto &record : result.log) {
        if (record.component == component && record.kind == kind) {
            return true;
        }
    }
    return false;
}

/// The MTC creates the echo, sends to it, and waits for the answer within a
/// second: a receive branch passes, a timeout branch fails.
std::pair<Scripted::Step, Scripted::Step> tester() {
    return {[](ComponentContext &context, Scripted &) {
                context.create("echo");
                context.send("p", message("ping"));
                context.startTimer("reply", SECOND);
            },
            repliesInTime()};
}

TEST(TestVerdict, OnlyEverBecomesWorse) {
    EXPECT_EQ(SCE::Test::worse(Verdict::Pass, Verdict::None), Verdict::Pass);
    EXPECT_EQ(SCE::Test::worse(Verdict::Pass, Verdict::Inconclusive), Verdict::Inconclusive);
    EXPECT_EQ(SCE::Test::worse(Verdict::Fail, Verdict::Pass), Verdict::Fail);
    EXPECT_EQ(SCE::Test::worse(Verdict::Fail, Verdict::Error), Verdict::Error);
}

TEST(TestPort, ASnapshotSeesOnlyWhatWasQueuedWhenItWasTaken) {
    Port port;
    port.takeSnapshot();
    EXPECT_TRUE(port.enqueue(message("late")));
    EXPECT_EQ(port.snapshot(), nullptr) << "a message that arrives after the snapshot is not in it";
    port.takeSnapshot();
    ASSERT_NE(port.snapshot(), nullptr);
    EXPECT_TRUE(port.enqueue(message("behind")));
    EXPECT_EQ(port.snapshot()->event, "late") << "a later message goes behind the head";
    EXPECT_EQ(port.removeHead().event, "late");
    EXPECT_EQ(port.size(), 1u);
}

TEST(TestTimer, TimesOutAtItsInstantAndRestartsWhenStartedAgain) {
    Timer timer;
    timer.start(0, 10);
    timer.update(9);
    EXPECT_EQ(timer.status(), TimerStatus::Running);
    timer.start(5, 10);
    EXPECT_EQ(timer.expiry(), std::optional<Instant>(15)) << "a running timer that is started again restarts";
    timer.update(15);
    EXPECT_EQ(timer.status(), TimerStatus::Timeout);
    timer.takeSnapshot();
    EXPECT_TRUE(timer.snapshotTimedOut());
    timer.timeoutTaken();
    EXPECT_EQ(timer.status(), TimerStatus::Idle);
    timer.stop();
    EXPECT_EQ(timer.status(), TimerStatus::Idle) << "stopping a timer that is not running does nothing";
}

/// P6, P9, §3.2: a message sent in a round is taken in a later round, and the
/// whole exchange happens at one instant, because a branch fired in each round.
TEST(TestCaseRunTest, AnAnsweredRequestPassesWithoutTimeMoving) {
    Machines machines;
    machines.types["Tester"] = tester();
    machines.types["Echo"] = {[](ComponentContext &, Scripted &) {},
                              [](ComponentContext &context, Scripted &) {
                                  if (context.snapshotOf("q") != nullptr) {
                                      EXPECT_EQ(context.receive("q").event, "ping");
                                      context.send("q", message("pong"));
                                  }
                              }};
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(mtcAndEcho(), machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Pass);
    EXPECT_EQ(result.endedAt, 0);
    EXPECT_TRUE(logged(result, "echo", LogKind::Kill)) << "the MTC's end removes the PTC (P10)";
}

/// P7, §3.3: with nothing to receive, time advances to the timer's instant.
TEST(TestCaseRunTest, AnUnansweredRequestFailsWhenItsTimerExpires) {
    Machines machines;
    machines.types["Tester"] = tester();
    machines.types["Echo"] = {[](ComponentContext &, Scripted &) {}, [](ComponentContext &, Scripted &) {}};
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(mtcAndEcho(), machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Fail);
    EXPECT_EQ(result.endedAt, SECOND);
}

/// P13: no branch can fire and no instant is pending, so the test case can
/// never end; the runtime ends it with error.
TEST(TestCaseRunTest, ATestCaseThatCanNeverEndIsAnError) {
    const Configuration configuration = mapped("Waiter");
    Machines machines;
    machines.types["Waiter"] = {[](ComponentContext &, Scripted &) {}, [](ComponentContext &, Scripted &) {}};
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    EXPECT_TRUE(logged(result, "mtc", LogKind::Error));
    ASSERT_TRUE(result.error.has_value());
    EXPECT_EQ(result.error->cause, ErrorCause::NeverEnds);
    EXPECT_EQ(result.error->component, "mtc");
}

/// P11: the guard instant ends a test case that has not ended, with error.
TEST(TestCaseRunTest, TheGuardEndsATestCaseWithError) {
    const Configuration configuration = mapped("Waiter");
    Machines machines;
    machines.types["Waiter"] = {[](ComponentContext &context, Scripted &) { context.setverdict(Verdict::Pass, ""); },
                                [](ComponentContext &, Scripted &) {}};
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, 5 * SECOND).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    EXPECT_EQ(result.endedAt, 5 * SECOND);
    ASSERT_TRUE(result.error.has_value());
    EXPECT_EQ(result.error->cause, ErrorCause::Guard);
    EXPECT_EQ(result.error->detail, "the test case did not end within its guard of 5000000 microseconds");
}

/// §2.2, §12.2: a mapped port's sends reach the adapter, and the trace's
/// inputs reach the port at their instants.
TEST(TestCaseRunTest, AMappedPortTalksToTheSystemAdapterOnTheLogicalClock) {
    Configuration configuration;
    configuration.mtcType = "Tester";
    configuration.portsOfType = {{"Tester", {"p"}}};
    configuration.timersOfType = {{"Tester", {"reply"}}};
    configuration.mappings = {{{"mtc", "p"}, "sut"}};
    Machines machines;
    machines.types["Tester"] = {[](ComponentContext &context, Scripted &) {
                                    context.send("p", message("ping"));
                                    context.startTimer("reply", SECOND);
                                },
                                tester().second};
    TraceAdapter adapter({{500, "sut", "pong"}});
    TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Pass);
    EXPECT_FALSE(result.error.has_value()) << "a verdict that is no error has no cause";
    EXPECT_EQ(result.endedAt, 500);
    ASSERT_EQ(adapter.sent.size(), 1u);
    EXPECT_EQ(adapter.sent[0].systemPort, "sut");
    EXPECT_EQ(adapter.sent[0].event, "ping");
}

/// P9, P14: a removed PTC's verdict still counts in the test case verdict.
TEST(TestCaseRunTest, ARemovedPtcsVerdictStillCounts) {
    Configuration configuration = mtcAndEcho();
    Machines machines;
    machines.types["Tester"] = {[](ComponentContext &context, Scripted &) {
                                    context.create("echo");
                                    context.startTimer("reply", 10);
                                },
                                [](ComponentContext &context, Scripted &self) {
                                    if (context.timedOut("reply")) {
                                        context.timeout("reply");
                                        context.kill("echo");
                                        context.setverdict(Verdict::Pass, "");
                                        self.end();
                                    }
                                }};
    machines.types["Echo"] = {[](ComponentContext &context, Scripted &) { context.setverdict(Verdict::Fail, ""); },
                              [](ComponentContext &, Scripted &) {}};
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Fail);
}

/// §3.2 step 4: components select one at a time in creation order, so when
/// the MTC terminates in a round, a PTC that would have selected after it in
/// that round does not.
TEST(TestCaseRunTest, NothingSelectsAfterTheMtcTerminatesInTheRound) {
    Configuration configuration = mtcAndEcho();
    configuration.timersOfType["Echo"] = {"late"};
    Machines machines;
    machines.types["Tester"] = {[](ComponentContext &context, Scripted &) {
                                    context.create("echo");
                                    context.startTimer("reply", 10);
                                },
                                [](ComponentContext &context, Scripted &self) {
                                    if (context.timedOut("reply")) {
                                        context.timeout("reply");
                                        context.setverdict(Verdict::Pass, "");
                                        self.end();
                                    }
                                }};
    machines.types["Echo"] = {[](ComponentContext &context, Scripted &) { context.startTimer("late", 10); },
                              [](ComponentContext &context, Scripted &) {
                                  if (context.timedOut("late")) {
                                      context.timeout("late");
                                      context.setverdict(Verdict::Fail, "");
                                  }
                              }};
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Pass);
    EXPECT_FALSE(logged(result, "echo", LogKind::Timeout));
}

/// P2, P10: a PTC that terminates is in DONE from the next snapshot on, and a
/// done branch removes nothing.
TEST(TestCaseRunTest, ADoneBranchSeesAPtcThatTerminated) {
    Configuration configuration = mtcAndEcho();
    Machines machines;
    machines.types["Tester"] = {[](ComponentContext &context, Scripted &) { context.create("echo"); },
                                [](ComponentContext &context, Scripted &self) {
                                    if (context.done("echo")) {
                                        context.doneTaken("echo");
                                        context.kill("echo");
                                        self.end();
                                    }
                                }};
    machines.types["Echo"] = {[](ComponentContext &context, Scripted &self) {
                                  context.setverdict(Verdict::Pass, "");
                                  self.end();
                              },
                              [](ComponentContext &, Scripted &) {}};
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Pass);
    EXPECT_TRUE(logged(result, "echo", LogKind::Done));
}

/// P2, §12.3: a receive branch with a template matches only a message of its
/// record, under its record's event, whose value its `match` holds; the guard
/// reads the snapshot and removes nothing.
TEST(TestCaseRunTest, AReceiveWithATemplateMatchesOnlyItsRecordsValue) {
    const Configuration configuration = mapped("Reader");
    std::vector<std::string> seen;
    Machines machines;
    machines.types["Reader"] = {[](ComponentContext &, Scripted &) {},
                                [&seen](ComponentContext &context, Scripted &self) {
                                    const auto isSeven = [](const int &value) { return value == 7; };
                                    if (SCE::Test::receives<int>(context, "p", "number", isSeven)) {
                                        seen.push_back("seven");
                                        EXPECT_TRUE(SCE::Test::receives<int>(context, "p", "number", isSeven))
                                            << "a guard that matched removed the message";
                                        context.receive("p");
                                        self.end();
                                    } else if (context.snapshotOf("p") != nullptr) {
                                        seen.push_back(context.snapshotOf("p")->event);
                                        context.receive("p");
                                    }
                                }};

    class Inputs : public TraceAdapter {
    public:
        std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) override {
            std::vector<std::pair<std::string, Crossing>> due;
            if (now == 0 && !given_) {
                given_ = true;
                const auto written = [](const std::string &text) { return SCE::Test::Canonical::text(text); };
                const auto number = [](const int &n) { return SCE::Test::Canonical::integer(n); };
                due.emplace_back("sut", Message{"number", SCE::Test::messageValue(std::string("7"), "text", written)});
                due.emplace_back("sut", Message{"other", SCE::Test::messageValue(7, "number", number)});
                due.emplace_back("sut", Message{"number", SCE::Test::messageValue(6, "number", number)});
                due.emplace_back("sut", Message{"number", SCE::Test::messageValue(7, "number", number)});
            }
            return due;
        }

    private:
        bool given_ = false;
    };

    Inputs adapter;
    TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(seen, (std::vector<std::string>{"number", "other", "number", "seven"}))
        << "a value of another type, another event and another value do not match";
    EXPECT_EQ(result.verdict, Verdict::None);
}

/// The run of an MTC that takes whatever comes on `p` and passes, in the
/// configuration whose system port `sut` takes the message type `number`, a C++
/// `int`, and which @p input arrives on.
TestCaseResult runWithInput(Crossing input) {
    class OneInput : public TraceAdapter {
    public:
        explicit OneInput(Crossing input) : input_(std::move(input)) {}

        std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant) override {
            std::vector<std::pair<std::string, Crossing>> due;
            if (input_) {
                due.emplace_back("sut", std::move(*input_));
                input_.reset();
            }
            return due;
        }

    private:
        std::optional<Crossing> input_;
    };

    Machines machines;
    machines.types["Taker"] = {[](ComponentContext &, Scripted &) {},
                               [](ComponentContext &context, Scripted &self) {
                                   if (context.snapshotOf("p") != nullptr) {
                                       context.receive("p");
                                       context.setverdict(Verdict::Pass, "");
                                       self.end();
                                   }
                               }};
    Configuration configuration = mapped("Taker");
    configuration.systemPorts = {SCE::Test::SystemPort{"sut", {SCE::Test::PortMessage::value<int>("number")}, {}, {}}};
    OneInput adapter(std::move(input));
    return TestCaseRun(configuration, machines.factory(), adapter, std::nullopt).run();
}

/// The number 7, a message of the type `number`, held as a `Held`.
template <typename Held> Message number() {
    return Message{"number", SCE::Test::messageValue(Held{7}, "number",
                                                     [](const Held &n) { return SCE::Test::Canonical::integer(n); })};
}

/// docs/adr/0247, D6: an input whose value is of another C++ type than the
/// configuration's unit gives its message type would match no template, and the
/// test case would end by a timeout that says nothing of it. It is a dynamic
/// error which names the type and what to do, and it reaches no queue and no
/// test log.
TEST(TestCaseRunTest, AnInputThatIsAValueOfAnotherTypeThanTheUnitsIsRefusedByName) {
    EXPECT_EQ(runWithInput(number<int>()).verdict, Verdict::Pass);

    const TestCaseResult result = runWithInput(number<std::uint32_t>());
    EXPECT_EQ(result.verdict, Verdict::Error);
    ASSERT_TRUE(result.error.has_value());
    EXPECT_EQ(result.error->cause, ErrorCause::DynamicError);
    EXPECT_EQ(result.error->component, "mtc");
    EXPECT_EQ(result.error->detail,
              "an input of 'number' on system port 'sut' is a value of another C++ type than the configuration's unit "
              "gives 'number': make the message with the unit");
    EXPECT_EQ(ScriptedComponents::kinds(result.records),
              (std::vector<std::string>{"test-case-started", "component-created", "verdict-set", "test-case-ended"}));
}

/// docs/adr/0102, section 2.2: only a message of a codec type crosses as its
/// octets; those of any other type are a dynamic error, named.
TEST(TestCaseRunTest, AnInputOfOctetsOfATypeThatIsNoCodecIsRefusedByName) {
    const TestCaseResult result = runWithInput(EncodedMessage{"number", {0x07}});
    EXPECT_EQ(result.verdict, Verdict::Error);
    ASSERT_TRUE(result.error.has_value());
    EXPECT_EQ(result.error->cause, ErrorCause::DynamicError);
    EXPECT_EQ(result.error->detail, "an input of 'number' on system port 'sut' comes as octets, and 'number' is no "
                                    "codec type of the configuration");
}

/// §11.5, §11.8: a component reads the module parameters of its run into its
/// variables before it starts, as a generated machine reads each through the
/// reader of the type it declares.
Scripted::Step readsJob(std::optional<std::uint32_t> &job) {
    return [&job](ComponentContext &context, Scripted &self) {
        const bool read = context.readModuleParameters([&job](const SCE::Test::ModuleParameters &given) {
            job = SCE::Saved::savedReadUint32(given.of("job"), "job");
        });
        if (!read) {
            return;
        }
        context.setverdict(Verdict::Pass, "");
        self.end();
    };
}

/// §11.8: the value the run is given is the one the component reads, and the
/// component starts on it.
TEST(TestCaseRunTest, AComponentReadsTheModuleParameterItsRunIsGiven) {
    std::optional<std::uint32_t> job;
    Machines machines;
    machines.types["Reader"] = {readsJob(job), [](ComponentContext &, Scripted &) {}};
    SCE::Test::ModuleParameters parameters;
    parameters.set("job", SCE::Saved::savedWriteUint32(7));
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(lone("Reader"), machines.factory(), adapter, std::nullopt, parameters).run();
    EXPECT_EQ(job, std::optional<std::uint32_t>(7));
    EXPECT_EQ(result.verdict, Verdict::Pass);
}

/// P13: a module parameter the run has no value for is a dynamic error, named
/// in the log, and the component goes no further than the read.
TEST(TestCaseRunTest, AModuleParameterTheRunIsNotGivenIsAnError) {
    std::optional<std::uint32_t> job;
    Machines machines;
    machines.types["Reader"] = {readsJob(job), [](ComponentContext &, Scripted &) {}};
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(lone("Reader"), machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    EXPECT_FALSE(job.has_value());
    ASSERT_FALSE(result.log.empty());
    EXPECT_EQ(result.log.back().kind, LogKind::Error);
    EXPECT_NE(result.log.back().detail.find("'job'"), std::string::npos) << result.log.back().detail;
}

/// P13: a value that is not of the type the component declares is refused as a
/// restored value of another type is, and not converted.
TEST(TestCaseRunTest, AModuleParameterOfAnotherTypeIsAnError) {
    std::optional<std::uint32_t> job;
    Machines machines;
    machines.types["Reader"] = {readsJob(job), [](ComponentContext &, Scripted &) {}};
    SCE::Test::ModuleParameters parameters;
    parameters.set("job", SCE::Saved::savedWriteString("seven"));
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(lone("Reader"), machines.factory(), adapter, std::nullopt, parameters).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    EXPECT_FALSE(job.has_value());
    EXPECT_TRUE(logged(result, "mtc", LogKind::Error));
}

/// P13: a component type the factory of machines makes no machine for ends the
/// run with error where a component of it is created.
TEST(TestCaseRunTest, AComponentTypeWithNoMachineIsAnError) {
    SCE::Test::MachineFactory none = [](const std::string &) -> std::unique_ptr<ComponentMachine> { return nullptr; };
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(lone("Ghost"), none, adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    EXPECT_TRUE(logged(result, "mtc", LogKind::Error));
    EXPECT_FALSE(logged(result, "mtc", LogKind::Start)) << "no component of the type was created";
}

/// P6, P13: a send on a port whose peer is not present is a dynamic error.
TEST(TestCaseRunTest, ASendToAnAbsentPeerIsAnError) {
    Configuration configuration = mtcAndEcho();
    Machines machines;
    machines.types["Tester"] = {[](ComponentContext &context, Scripted &) { context.send("p", message("ping")); },
                                [](ComponentContext &, Scripted &) {}};
    TraceAdapter adapter;
    TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    EXPECT_EQ(result.endedAt, 0);
}

// ── The runner of a suite (test/Suite.h, P11) ────────────────────────

/// The adapters of a suite's run, each a fresh TraceAdapter, recording the test
/// case each was built for.
SCE::Test::AdapterFactory tracing(std::vector<std::string> &built) {
    return [&built](const SCE::Test::TestBed &bed) -> std::unique_ptr<SystemAdapter> {
        built.push_back(bed.testCase);
        return std::make_unique<TraceAdapter>();
    };
}

/// P11: the runner runs the test cases a world selects, in the suite's order,
/// and skips the others; a test case with no selection runs in every world.
TEST(TestSuiteRun, RunsTheTestCasesAWorldSelectsInTheSuitesOrder) {
    SCE::Test::Suite suite;
    suite.name = "ordered";
    suite.features = {{"x", {}}, {"y", {}}};
    suite.executes.push_back(SCE::Test::Execute{endsWith("first", "First", Verdict::Pass), std::nullopt, nullptr});
    suite.executes.push_back(
        SCE::Test::Execute{endsWith("second", "Second", Verdict::Fail), std::nullopt,
                           [](const SCE::Test::Features &world) { return SCE::Test::enabled(world, "x"); }});
    suite.executes.push_back(
        SCE::Test::Execute{endsWith("third", "Third", Verdict::Inconclusive), std::nullopt,
                           [](const SCE::Test::Features &world) { return SCE::Test::enabled(world, "y"); }});
    std::vector<std::string> built;
    const auto results = SCE::Test::runSuite(suite, {"y"}, tracing(built));
    ASSERT_EQ(results.size(), 2u);
    EXPECT_EQ(results[0].testCase, "first");
    EXPECT_EQ(results[0].verdict(), Verdict::Pass);
    EXPECT_EQ(results[1].testCase, "third");
    EXPECT_EQ(results[1].verdict(), Verdict::Inconclusive);
    EXPECT_EQ(built, (std::vector<std::string>{"first", "third"})) << "an adapter is built for each case run";
}

/// P11: each test case is a fresh run from NOW = 0 under its own guard.
TEST(TestSuiteRun, EachTestCaseIsAFreshRunUnderItsOwnGuard) {
    Machines waiting;
    waiting.types["Waiter"] = {[](ComponentContext &, Scripted &) {}, [](ComponentContext &, Scripted &) {}};
    Configuration waiter = lone("Waiter");
    SCE::Test::Suite suite;
    suite.name = "guarded";
    suite.executes.push_back(SCE::Test::Execute{
        SCE::Test::TestCase{"stuck", waiter, waiting.factory(), {}, SCE::Test::noInputs}, 5 * SECOND, nullptr});
    suite.executes.push_back(SCE::Test::Execute{endsWith("quick", "Quick", Verdict::Pass), std::nullopt, nullptr});
    std::vector<std::string> built;
    const auto results = SCE::Test::runSuite(suite, {}, tracing(built));
    ASSERT_EQ(results.size(), 2u);
    ASSERT_TRUE(results[0].end.result() != nullptr && results[1].end.result() != nullptr);
    EXPECT_EQ(results[0].verdict(), Verdict::Error);
    EXPECT_EQ(results[0].end.result()->endedAt, 5 * SECOND) << "the guard ends the first";
    EXPECT_EQ(results[1].verdict(), Verdict::Pass);
    EXPECT_EQ(results[1].end.result()->endedAt, 0) << "the second starts again at NOW = 0";
}

/// The suite whose one test case, `reads`, reads the module parameter `job`, a
/// `uint32` at the default @p standing where it has one, and hands @p job what its
/// component read.
SCE::Test::Suite suiteThatReadsAJob(std::optional<SCE::Saved::JsonValue> standing, std::optional<std::uint32_t> &job) {
    Machines machines;
    machines.types["Reader"] = {readsJob(job), [](ComponentContext &, Scripted &) {}};
    SCE::Test::Suite suite;
    suite.name = "parameters";
    suite.moduleParameters.push_back(
        SCE::Test::ModuleParameter{"job", SCE::Test::ParameterType::Integer::Uint32, std::move(standing)});
    suite.executes.push_back(SCE::Test::Execute{
        SCE::Test::TestCase{"reads", lone("Reader"), machines.factory(), {"job"}, SCE::Test::noInputs}, std::nullopt,
        nullptr});
    return suite;
}

/// What the run @p ask asks for is refused for, each refusal on a line, which it
/// must be; and the line of each is the exception's own.
template <typename Ask> std::string refusals(Ask ask) {
    try {
        ask();
    } catch (const SCE::Test::Refusals &refused) {
        std::string lines;
        for (const SCE::Test::Refusal &refusal : refused.all()) {
            lines += (lines.empty() ? "" : "\n") + refusal.text();
        }
        EXPECT_EQ(refused.what(), lines);
        return lines;
    }
    ADD_FAILURE() << "what is asked is refused";
    return "";
}

/// -1 §8.2.1: a value the caller gives a module parameter replaces the suite's
/// default, in the canonical form of its type or as the literal a command line
/// holds, and stands where there is no default.
TEST(TestSuiteRun, AValueGivenStandsInPlaceOfTheDefaultOfAModuleParameter) {
    const auto reads = [](const std::optional<SCE::Saved::JsonValue> &standing, const SCE::Test::GivenValues &given) {
        std::optional<std::uint32_t> job;
        std::vector<std::string> built;
        const auto results = SCE::Test::runSuite(suiteThatReadsAJob(standing, job), {}, tracing(built), given);
        EXPECT_EQ(results.size(), 1u);
        EXPECT_TRUE(!results.empty() && results[0].verdict() == Verdict::Pass);
        return job;
    };
    SCE::Test::GivenValues nine;
    nine.give("job", SCE::Test::Canonical::integer(std::uint32_t{9}));
    SCE::Test::GivenValues eleven;
    eleven.giveLiteral("job", "11");
    const SCE::Saved::JsonValue seven = SCE::Test::Canonical::integer(std::uint32_t{7});
    EXPECT_EQ(reads(seven, SCE::Test::GivenValues()), std::optional<std::uint32_t>(7)) << "the default";
    EXPECT_EQ(reads(seven, nine), std::optional<std::uint32_t>(9)) << "in place of the default";
    EXPECT_EQ(reads(std::nullopt, nine), std::optional<std::uint32_t>(9)) << "where there is no default";
    EXPECT_EQ(reads(std::nullopt, eleven), std::optional<std::uint32_t>(11)) << "the literal of a command line";
}

/// §12.4, docs/adr/0247, D4: what a run is asked with is judged before its first
/// test case, and everything that does not fit is refused at once: a feature the
/// world has without what it requires, and one the suite does not have; then the
/// module parameters in the suite's order, one that a test case reads and nothing
/// gives a value, and each value that is none of its type; and last the one the
/// suite does not declare. No adapter is built and nothing of any test case runs,
/// not of one nothing is wrong with either.
TEST(TestSuiteRun, EverythingThatDoesNotFitTheSuiteIsRefusedBeforeAnyTestCaseRuns) {
    using SCE::Test::ModuleParameter;
    namespace Canonical = SCE::Test::Canonical;
    namespace ParameterType = SCE::Test::ParameterType;
    SCE::Test::TestCase answers = endsWith("answers_in_time", "Tester", Verdict::Pass);
    answers.moduleParameters = {"answer_limit_ms", "device_address"};
    SCE::Test::Suite suite;
    suite.name = "bench";
    suite.features = {{"retry", {}}, {"retry-twice", {"retry"}}};
    suite.moduleParameters = {
        ModuleParameter{"device_address", ParameterType::Text{64}, std::nullopt},
        ModuleParameter{"access_key", ParameterType::Bytes{16}, std::nullopt},
        ModuleParameter{"expected_mode", ParameterType::Enum{"device_mode", {"idle", "active", "faulted"}},
                        Canonical::enumerated("idle")},
        ModuleParameter{"answer_limit_ms", ParameterType::Integer::Uint32, Canonical::integer(std::uint32_t{500})},
        ModuleParameter{"unread", ParameterType::Integer::Uint32, std::nullopt},
    };
    suite.executes.push_back(SCE::Test::Execute{endsWith("quick", "Quick", Verdict::Pass), std::nullopt, nullptr});
    suite.executes.push_back(SCE::Test::Execute{answers, std::nullopt, nullptr});
    SCE::Test::GivenValues given;
    given.give("access_key", Canonical::text("0AF"));
    given.giveLiteral("answer_limit_ms", "-1");
    given.give("device_addres", Canonical::text("bench-3"));
    given.give("expected_mode", Canonical::text("sleeping"));
    std::vector<std::string> built;
    const std::string refused = "feature retry-twice: requirement-missing: retry-twice requires retry, which the world "
                                "does not have\n"
                                "feature turbo: unknown: the suite has no such feature\n"
                                "module-parameter device_address: missing: answers_in_time reads it and it has no "
                                "default\n"
                                "module-parameter access_key: wrong-form: octets are written as pairs of upper-case "
                                "hex digits\n"
                                "module-parameter expected_mode: no-such-variant: a device_mode is one of idle, "
                                "active, faulted\n"
                                "module-parameter answer_limit_ms: out-of-range: a uint32 is at least 0\n"
                                "module-parameter device_addres: unknown: the suite declares no such module parameter";
    const SCE::Test::Features world{"retry-twice", "turbo"};
    EXPECT_EQ(refusals([&] { SCE::Test::runSuite(suite, world, tracing(built), given); }), refused);
    EXPECT_TRUE(built.empty()) << "no adapter is built";

    std::vector<std::string> asked;
    const auto traces = [&asked](const std::string &testCase) {
        asked.push_back(testCase);
        SCE::Test::Trace trace;
        trace.suite = "bench";
        trace.testCase = testCase;
        return trace;
    };
    EXPECT_EQ(refusals([&] { SCE::Test::runSuiteWithTraces(suite, world, traces, given); }), refused);
    EXPECT_TRUE(asked.empty()) << "no trace is asked for";

    SCE::Test::GivenValues fitting;
    fitting.give("device_address", Canonical::text("bench-3"));
    EXPECT_EQ(SCE::Test::runSuite(suite, {"retry", "retry-twice"}, tracing(built), fitting).size(), 2u)
        << "a parameter no test case reads needs no value";
}

/// §12.4: only a test case the world selects has to have its values, and a module
/// parameter a test case reads that a suite written by hand does not declare is
/// refused as one that has none.
TEST(TestSuiteRun, ATestCaseTheWorldDoesNotSelectNeedsNoValue) {
    std::optional<std::uint32_t> job;
    SCE::Test::Suite suite = suiteThatReadsAJob(std::nullopt, job);
    suite.features = {{"x", {}}};
    suite.executes[0].selection = [](const SCE::Test::Features &world) { return SCE::Test::enabled(world, "x"); };
    const SCE::Test::GivenValues none;
    EXPECT_TRUE(suite.judged({}, none).values().empty());
    EXPECT_EQ(refusals([&] { suite.judged({"x"}, none); }),
              "module-parameter job: missing: reads reads it and it has no default");
    suite.moduleParameters.clear();
    EXPECT_EQ(refusals([&] { suite.judged({"x"}, none); }),
              "module-parameter job: missing: a test case reads it and the suite does not declare it");
}

/// The suite whose one test case, `linked`, maps two system ports. It hands the
/// adapter of the first a value the document fixes and the values of three module
/// parameters, two of which have no default, and the adapter of the second none;
/// its component reads a fourth.
SCE::Test::Suite suiteWhoseMapHandsValuesOver() {
    using SCE::Test::FixedValue;
    using SCE::Test::FromModuleParameter;
    using SCE::Test::MapParam;
    using SCE::Test::ModuleParameter;
    using SCE::Test::PortMessage;
    using SCE::Test::SystemPort;
    namespace ParameterType = SCE::Test::ParameterType;
    SCE::Test::TestCase linked = endsWith("linked", "Linked", Verdict::Pass);
    linked.configuration.mappings = {{{"mtc", "control"}, "upper"}, {{"peer", "link"}, "sut"}};
    linked.moduleParameters = {"patience"};
    linked.configuration.systemPorts = {
        SystemPort{"sut",
                   {PortMessage::value<int>("sign")},
                   {PortMessage::value<int>("frame")},
                   {MapParam{"opens_the_link", FixedValue{SCE::Saved::savedWriteBool(true)}},
                    MapParam{"link_address", FromModuleParameter{"device_address"}},
                    MapParam{"link_key", FromModuleParameter{"access_key"}},
                    MapParam{"link_limit", FromModuleParameter{"answer_limit_ms"}}}},
        SystemPort{"upper", {}, {PortMessage::value<int>("mode_request")}, {}},
    };
    SCE::Test::Suite suite;
    suite.name = "linking";
    suite.moduleParameters = {
        ModuleParameter{"device_address", ParameterType::Text{64}, std::nullopt},
        ModuleParameter{"access_key", ParameterType::Bytes{16}, std::nullopt},
        ModuleParameter{"answer_limit_ms", ParameterType::Integer::Uint32,
                        SCE::Test::Canonical::integer(std::uint32_t{500})},
        ModuleParameter{"patience", ParameterType::Integer::Uint32, SCE::Test::Canonical::integer(std::uint32_t{7})},
    };
    suite.executes.push_back(SCE::Test::Execute{linked, std::nullopt, nullptr});
    return suite;
}

/// The names of @p types, in their order.
std::vector<std::string> typeNames(const std::vector<SCE::Test::PortMessage> &types) {
    std::vector<std::string> names;
    for (const SCE::Test::PortMessage &type : types) {
        names.push_back(type.typeName);
    }
    return names;
}

/// docs/adr/0247, D6 and D12: what makes an adapter is told of each system port
/// the test case maps, in the order its configuration declares them: the port of
/// the component behind it, the message types of its two lists, and what its map
/// hands over by the names the type of the port declares, a value the document
/// fixes beside one that was given and a default. What the components read and no
/// map names is not told.
TEST(TestSuiteRun, AnAdapterIsToldOfThePortsItIsMadeForAndWhatTheirMapsHandOver) {
    SCE::Test::GivenValues given;
    given.give("device_address", SCE::Test::Canonical::text("bench-3"));
    given.give("access_key", SCE::Test::Canonical::text("0AFF"));
    std::vector<SCE::Test::TestBed> beds;
    const auto results = SCE::Test::runSuite(
        suiteWhoseMapHandsValuesOver(), {},
        [&beds](const SCE::Test::TestBed &bed) -> std::unique_ptr<SystemAdapter> {
            beds.push_back(bed);
            return std::make_unique<TraceAdapter>();
        },
        given);
    ASSERT_EQ(results.size(), 1u);
    EXPECT_EQ(results[0].verdict(), Verdict::Pass);
    ASSERT_EQ(beds.size(), 1u) << "one test case has one test bed";
    EXPECT_EQ(beds[0].testCase, "linked");
    ASSERT_EQ(beds[0].ports.size(), 2u);
    const SCE::Test::TestBedPort &sut = beds[0].ports[0];
    EXPECT_EQ(sut.systemPort, "sut");
    EXPECT_TRUE(sut.componentPort == (SCE::Test::Endpoint{"peer", "link"}));
    EXPECT_EQ(typeNames(sut.inputs), std::vector<std::string>{"sign"});
    EXPECT_EQ(typeNames(sut.outputs), std::vector<std::string>{"frame"});
    EXPECT_EQ(sut.values.values().size(), 4u) << "`patience`, which no map names, is not told";
    EXPECT_TRUE(SCE::Saved::savedReadBool(sut.values.of("opens_the_link"), "opens_the_link"));
    EXPECT_EQ(SCE::Saved::savedReadString(sut.values.of("link_address"), "link_address"), "bench-3");
    EXPECT_EQ(SCE::Saved::savedReadBytes(sut.values.of("link_key"), "link_key", 16),
              (std::vector<std::uint8_t>{0x0a, 0xff}));
    EXPECT_EQ(SCE::Saved::savedReadUint32(sut.values.of("link_limit"), "link_limit"), 500u);
    const SCE::Test::TestBedPort &upper = beds[0].ports[1];
    EXPECT_EQ(upper.systemPort, "upper");
    EXPECT_TRUE(upper.componentPort == (SCE::Test::Endpoint{"mtc", "control"}));
    EXPECT_TRUE(upper.inputs.empty());
    EXPECT_EQ(typeNames(upper.outputs), std::vector<std::string>{"mode_request"});
    EXPECT_TRUE(upper.values.values().empty());
}

/// §12.4, docs/adr/0247, D4 and D12: a module parameter a map hands over has to
/// have a value as one a component reads has, and to be declared.
TEST(TestSuiteRun, AModuleParameterOnlyAMapNamesHasToHaveAValue) {
    SCE::Test::Suite suite = suiteWhoseMapHandsValuesOver();
    const SCE::Test::GivenValues none;
    EXPECT_EQ(refusals([&] { suite.judged({}, none); }),
              "module-parameter device_address: missing: linked reads it and it has no default\n"
              "module-parameter access_key: missing: linked reads it and it has no default");
    suite.moduleParameters.erase(suite.moduleParameters.begin());
    EXPECT_EQ(refusals([&] { suite.judged({}, none); }),
              "module-parameter access_key: missing: linked reads it and it has no default\n"
              "module-parameter device_address: missing: a test case reads it and the suite does not declare it");
}

/// §12.4, docs/adr/0247, D6: a test case for which no adapter could be made never
/// started: it has no verdict, no record and so no test log, which states a
/// verdict. It says why, and the test case after it is run. Where the wait of the
/// making was ended by the stop of the run, what the maker answered is no failure,
/// and the run was stopped.
TEST(TestSuiteRun, ATestCaseWhoseAdapterCannotBeMadeHasNoVerdict) {
    SCE::Test::Suite suite;
    suite.name = "unadapted";
    for (const char *name : {"unreachable", "none_given", "stopped", "reached"}) {
        suite.executes.push_back(SCE::Test::Execute{endsWith(name, "Only", Verdict::Pass), std::nullopt, nullptr});
    }
    const auto results =
        SCE::Test::runSuite(suite, {}, [](const SCE::Test::TestBed &bed) -> std::unique_ptr<SystemAdapter> {
            if (bed.testCase == "reached") {
                return std::make_unique<TraceAdapter>();
            }
            if (bed.testCase == "none_given") {
                return nullptr;
            }
            if (bed.testCase == "stopped") {
                bed.stop.stop();
            }
            throw SCE::Test::TestSystemFailure(SCE::Test::AdapterFailure::UpperTesterUnreachable,
                                               "the upper tester did not answer");
        });
    ASSERT_EQ(results.size(), 4u);
    const SCE::Test::FailedRun *unreachable = results[0].end.failed();
    ASSERT_NE(unreachable, nullptr);
    EXPECT_EQ(unreachable->failure.text(), "upper-tester-unreachable: the upper tester did not answer");
    EXPECT_EQ(unreachable->failedAt, 0);
    EXPECT_TRUE(unreachable->log.empty() && unreachable->records.empty());
    EXPECT_FALSE(unreachable->closeFailure.has_value()) << "there is no adapter to close";
    const SCE::Test::FailedRun *noneGiven = results[1].end.failed();
    ASSERT_NE(noneGiven, nullptr);
    EXPECT_EQ(noneGiven->failure.text(), "adapter-missing: no system adapter is given for the test case");
    const SCE::Test::StoppedRun *stopped = results[2].end.stopped();
    ASSERT_NE(stopped, nullptr);
    EXPECT_TRUE(stopped->log.empty() && stopped->records.empty());
    for (std::size_t at = 0; at < 3; ++at) {
        EXPECT_FALSE(results[at].verdict().has_value()) << results[at].testCase;
        EXPECT_FALSE(results[at].canonicalLog(suite.name).has_value()) << results[at].testCase;
    }
    EXPECT_EQ(results[3].verdict(), Verdict::Pass);
    EXPECT_TRUE(results[3].canonicalLog(suite.name).has_value());
}

// ── The test log (docs/SCE_TEST_PROFILE.md §12.5; docs/adr/0091, C3) ─
//
// Each record written where the semantics places its event, in the order the
// rounds produce them, and the whole log in its one canonical text. The twins
// are the Rust runtime's, module `the_test_log` of
// backends/rust/runtime/tests/a_test_case_runs_as_the_test_profile_says.rs,
// whose logs these are byte for byte.

/// An MTC and its echo, joined `p` to `q`; the MTC has two timers.
Configuration pinging() {
    Configuration configuration;
    configuration.mtcType = "Tester";
    configuration.ptcTypes = {{"echo", "Echo"}};
    configuration.portsOfType = {{"Tester", {"p"}}, {"Echo", {"q"}}};
    configuration.timersOfType = {{"Tester", {"t", "s"}}};
    configuration.connections = {{{"mtc", "p"}, {"echo", "q"}}};
    return configuration;
}

/// The ping's value, a record of one number of the record type `ping`, as the
/// unit of a template over it writes it.
Message ping(std::uint32_t n) {
    return Message{"ping", SCE::Test::messageValue(n, "ping", [](const std::uint32_t &held) {
                       return SCE::Test::Canonical::record({{"n", SCE::Test::Canonical::integer(held)}});
                   })};
}

/// The MTC creates the echo, pings it, starts two timers and logs; at the first
/// timer's timeout it stops the second, and the first again, which no longer
/// runs, and passes. The echo takes the ping, passes with a reason, and
/// terminates.
Machines pingingMachines() {
    Machines machines;
    machines.types["Tester"] = {[](ComponentContext &context, Scripted &) {
                                    context.create("echo");
                                    context.send("p", ping(3));
                                    context.startTimer("t", 10);
                                    context.startTimer("s", 20);
                                    context.log("asked \"echo\"");
                                },
                                [](ComponentContext &context, Scripted &self) {
                                    if (context.timedOut("t")) {
                                        context.timeout("t");
                                        context.stopTimer("s");
                                        context.stopTimer("t");
                                        context.setverdict(Verdict::Pass, "");
                                        self.end();
                                    }
                                }};
    machines.types["Echo"] = {[](ComponentContext &, Scripted &) {},
                              [](ComponentContext &context, Scripted &self) {
                                  if (context.snapshotOf("q") != nullptr) {
                                      context.receive("q");
                                      context.setverdict(Verdict::Pass, "pinged");
                                      self.end();
                                  }
                              }};
    return machines;
}

/// A suite of the one test case @p testCase, named `logged_suite`.
SCE::Test::Suite suiteOf(SCE::Test::TestCase testCase) {
    SCE::Test::Suite suite;
    suite.name = "logged_suite";
    suite.executes.push_back(SCE::Test::Execute{std::move(testCase), std::nullopt, nullptr});
    return suite;
}

/// P4, P6, P7, P8, P9, P10, P12, P14: the whole log of a run through the
/// suite's runner. The echo's work comes in the round after the MTC's start, at
/// NOW = 0, the timeout at 10; the stop of a timer that no longer runs, and the
/// removal of the terminated echo when the MTC ends, write no record.
TEST(TheTestLog, ARunWritesEachRecordWhereItsEventHappens) {
    const SCE::Test::Suite suite =
        suiteOf(SCE::Test::TestCase{"pings_the_echo", pinging(), pingingMachines().factory(), {}, SCE::Test::noInputs});
    std::vector<std::string> built;
    const auto results = SCE::Test::runSuite(suite, {}, tracing(built));
    ASSERT_EQ(results.size(), 1u);
    EXPECT_EQ(results[0].canonicalLog(suite.name),
              "{\"records\":["
              "{\"at\":\"0\",\"kind\":\"test-case-started\"},"
              "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"component-created\",\"type\":\"Tester\"},"
              "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"component-created\",\"type\":\"Echo\"},"
              "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"message-sent\",\"port\":\"p\","
              "\"type\":\"ping\",\"value\":{\"n\":\"3\"}},"
              "{\"at\":\"0\",\"component\":\"mtc\",\"duration_us\":\"10\",\"kind\":\"timer-started\","
              "\"timer\":\"t\"},"
              "{\"at\":\"0\",\"component\":\"mtc\",\"duration_us\":\"20\",\"kind\":\"timer-started\","
              "\"timer\":\"s\"},"
              "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"log\",\"text\":\"asked \\\"echo\\\"\"},"
              "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"message-received\",\"port\":\"q\","
              "\"type\":\"ping\",\"value\":{\"n\":\"3\"}},"
              "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"verdict-set\",\"reason\":\"pinged\","
              "\"verdict\":\"pass\"},"
              "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"component-done\",\"verdict\":\"pass\"},"
              "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"timer-timed-out\",\"timer\":\"t\"},"
              "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"timer-stopped\",\"timer\":\"s\"},"
              "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"verdict-set\",\"verdict\":\"pass\"},"
              "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"component-done\",\"verdict\":\"pass\"},"
              "{\"at\":\"10\",\"kind\":\"test-case-ended\",\"verdict\":\"pass\"}"
              "],\"schema\":\"sce-test-log.v1\",\"suite\":\"logged_suite\","
              "\"test_case\":\"pings_the_echo\",\"verdict\":\"pass\"}");
}

/// P9: the kill of a PTC that still runs writes `component-killed` where it
/// happens, before what the killer does next; a second kill of it finds
/// nothing present and writes nothing. The MTC's end then removes no PTC, so
/// the end writes no kill either (P10).
TEST(TheTestLog, AKillWritesItsRecordWhereItHappens) {
    Machines machines;
    machines.types["Tester"] = {[](ComponentContext &context, Scripted &) {
                                    context.create("echo");
                                    context.startTimer("reply", 10);
                                },
                                [](ComponentContext &context, Scripted &self) {
                                    if (context.timedOut("reply")) {
                                        context.timeout("reply");
                                        context.kill("echo");
                                        context.kill("echo");
                                        context.setverdict(Verdict::Pass, "");
                                        self.end();
                                    }
                                }};
    machines.types["Echo"] = {[](ComponentContext &, Scripted &) {}, [](ComponentContext &, Scripted &) {}};
    TraceAdapter adapter;
    const TestCaseResult result = TestCaseRun(mtcAndEcho(), machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Pass);
    EXPECT_EQ(result.canonicalLog("logged_suite", "kills_the_echo"),
              "{\"records\":["
              "{\"at\":\"0\",\"kind\":\"test-case-started\"},"
              "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"component-created\",\"type\":\"Tester\"},"
              "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"component-created\",\"type\":\"Echo\"},"
              "{\"at\":\"0\",\"component\":\"mtc\",\"duration_us\":\"10\",\"kind\":\"timer-started\","
              "\"timer\":\"reply\"},"
              "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"timer-timed-out\",\"timer\":\"reply\"},"
              "{\"at\":\"10\",\"component\":\"echo\",\"kind\":\"component-killed\"},"
              "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"verdict-set\",\"verdict\":\"pass\"},"
              "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"component-done\",\"verdict\":\"pass\"},"
              "{\"at\":\"10\",\"kind\":\"test-case-ended\",\"verdict\":\"pass\"}"
              "],\"schema\":\"sce-test-log.v1\",\"suite\":\"logged_suite\","
              "\"test_case\":\"kills_the_echo\",\"verdict\":\"pass\"}");
}

/// P13: an error the runtime sets is a verdict without the runtime's own
/// reason, which another runtime would not write alike.
TEST(TheTestLog, AnErrorTheRuntimeSetsIsLoggedWithoutItsCause) {
    Machines machines;
    machines.types["Waiter"] = {[](ComponentContext &, Scripted &) {}, [](ComponentContext &, Scripted &) {}};
    TraceAdapter adapter;
    const TestCaseResult result = TestCaseRun(lone("Waiter"), machines.factory(), adapter, 7).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    EXPECT_EQ(result.canonicalLog("logged_suite", "waits"),
              "{\"records\":["
              "{\"at\":\"0\",\"kind\":\"test-case-started\"},"
              "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"component-created\",\"type\":\"Waiter\"},"
              "{\"at\":\"7\",\"component\":\"mtc\",\"kind\":\"verdict-set\",\"verdict\":\"error\"},"
              "{\"at\":\"7\",\"kind\":\"test-case-ended\",\"verdict\":\"error\"}"
              "],\"schema\":\"sce-test-log.v1\",\"suite\":\"logged_suite\","
              "\"test_case\":\"waits\",\"verdict\":\"error\"}");
}

/// An MTC that restarts its timer of no duration `restarts` times, each time in
/// another round of the same instant, and then passes.
std::pair<Configuration, Machines> restartsAtOnce(int restarts) {
    Configuration configuration = lone("Tester");
    configuration.timersOfType = {{"Tester", {"reply"}}};
    auto left = std::make_shared<int>(restarts);
    Machines machines;
    machines.types["Tester"] = {[](ComponentContext &context, Scripted &) { context.startTimer("reply", 0); },
                                [left](ComponentContext &context, Scripted &self) {
                                    if (!context.timedOut("reply")) {
                                        return;
                                    }
                                    context.timeout("reply");
                                    if (*left == 0) {
                                        context.setverdict(Verdict::Pass, "");
                                        self.end();
                                    } else {
                                        --*left;
                                        context.startTimer("reply", 0);
                                    }
                                }};
    return {configuration, machines};
}

TestCaseResult runWithMaxRounds(const std::pair<Configuration, Machines> &made, std::uint32_t maxRounds) {
    TraceAdapter adapter;
    return TestCaseRun(made.first, made.second.factory(), adapter, std::nullopt).withMaxRounds(maxRounds).run();
}

/// docs/adr/0242, D7: the instant takes the rounds the test case allows, and the
/// round past them is a dynamic error at that NOW, with nothing of it delivered.
TEST(TestCaseRunTest, AnInstantTakesAtMostTheRoundsTheTestCaseAllows) {
    const TestCaseResult within = runWithMaxRounds(restartsAtOnce(2), 3);
    EXPECT_EQ(within.verdict, Verdict::Pass);

    const TestCaseResult past = runWithMaxRounds(restartsAtOnce(3), 3);
    EXPECT_EQ(past.verdict, Verdict::Error);
    EXPECT_EQ(past.endedAt, 0);
    EXPECT_TRUE(logged(past, "mtc", LogKind::Error));
}

/// The count is of one instant: a test case that takes a round or two at each of
/// many instants is not past a bound of two.
TEST(TestCaseRunTest, TheRoundsOfOneInstantAreNotThoseOfAnother) {
    Machines machines = ScriptedComponents::asksTheSut();
    TraceAdapter adapter({{500000, "sut", "pong"}});
    const TestCaseResult result =
        TestCaseRun(ScriptedComponents::askingTheSut(), machines.factory(), adapter, std::nullopt)
            .withMaxRounds(2)
            .run();
    EXPECT_EQ(result.verdict, Verdict::Pass);
}

/// An MTC whose echo's port holds one message and which sends it `sends` at
/// once, and then sets a verdict, which nothing after a dynamic error may do.
std::pair<Configuration, Machines> sendsToAFullQueue(int sends) {
    Configuration configuration = mtcAndEcho();
    configuration.capacitiesOfType = {{"Echo", {{"q", 1}}}};
    Machines machines;
    machines.types["Tester"] = {[sends](ComponentContext &context, Scripted &self) {
                                    context.create("echo");
                                    for (int sent = 0; sent < sends; ++sent) {
                                        context.send("p", message("ping"));
                                    }
                                    context.setverdict(Verdict::Pass, "");
                                    self.end();
                                },
                                ScriptedComponents::idle()};
    machines.types["Echo"] = {ScriptedComponents::idle(), ScriptedComponents::idle()};
    return {configuration, machines};
}

/// docs/adr/0242, D8: a message appended to a full queue is a dynamic error of
/// the sender; the test log holds its `message-sent`, the error verdict and the
/// end of the test case, and nothing the component did after.
TEST(TestCaseRunTest, ASendPastTheCapacityOfAQueueEndsTheTestCase) {
    TraceAdapter adapter;
    const auto within = sendsToAFullQueue(1);
    EXPECT_EQ(TestCaseRun(within.first, within.second.factory(), adapter, std::nullopt).run().verdict, Verdict::Pass);

    const auto past = sendsToAFullQueue(3);
    const TestCaseResult result = TestCaseRun(past.first, past.second.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    const std::vector<std::string> kinds = ScriptedComponents::kinds(result.records);
    const auto first = std::find(kinds.begin(), kinds.end(), "message-sent");
    EXPECT_EQ(std::vector<std::string>(first, kinds.end()),
              (std::vector<std::string>{"message-sent", "message-sent", "verdict-set", "test-case-ended"}));
}

/// The same of what the system adapter delivers, which the log does not record
/// as detected: it was never queued.
TEST(TestCaseRunTest, AnInputPastTheCapacityOfAQueueEndsTheTestCase) {
    Configuration configuration = mapped("Tester");
    configuration.capacitiesOfType = {{"Tester", {{"p", 1}}}};
    Machines machines;
    machines.types["Tester"] = {ScriptedComponents::idle(), ScriptedComponents::idle()};
    TraceAdapter adapter({{5, "sut", "first"}, {5, "sut", "second"}, {5, "sut", "third"}});
    const TestCaseResult result = TestCaseRun(configuration, machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    EXPECT_EQ(result.endedAt, 5);
    const std::vector<std::string> kinds = ScriptedComponents::kinds(result.records);
    EXPECT_EQ(std::count(kinds.begin(), kinds.end(), "message-detected"), 1);
}

/// A component whose macrostep was cut.
class Cut : public ComponentMachine {
public:
    void start(ComponentContext &context) override {
        context.setverdict(Verdict::Pass, "");
    }

    void deliverSnapshot() override {}

    bool terminated() const override {
        return false;
    }

    bool macrostepCut() const override {
        return true;
    }
};

/// docs/adr/0242, D6: a macrostep that was cut is a dynamic error, recorded as
/// every dynamic error is.
TEST(TestCaseRunTest, ACutMacrostepEndsTheTestCaseWithError) {
    TraceAdapter adapter;
    const SCE::Test::MachineFactory factory = [](const std::string &) -> std::unique_ptr<ComponentMachine> {
        return std::make_unique<Cut>();
    };
    const TestCaseResult result = TestCaseRun(mtcAndEcho(), factory, adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    const std::vector<std::string> kinds = ScriptedComponents::kinds(result.records);
    ASSERT_GE(kinds.size(), 2u);
    EXPECT_EQ(kinds[kinds.size() - 2], "verdict-set");
    EXPECT_EQ(kinds.back(), "test-case-ended");
}

/// docs/adr/0242, D9: nothing a component does after the error it raised
/// happens, the creation of a PTC among it.
TEST(TestCaseRunTest, AComponentCreatesNoPtcAfterTheErrorItRaised) {
    auto started = std::make_shared<bool>(false);
    Machines machines;
    machines.types["Tester"] = {[](ComponentContext &context, Scripted &self) {
                                    context.dynamicError("error.execution (test): raised");
                                    context.create("echo");
                                    self.end();
                                },
                                ScriptedComponents::idle()};
    machines.types["Echo"] = {[started](ComponentContext &, Scripted &) { *started = true; },
                              ScriptedComponents::idle()};
    TraceAdapter adapter;
    const TestCaseResult result = TestCaseRun(mtcAndEcho(), machines.factory(), adapter, std::nullopt).run();
    EXPECT_EQ(result.verdict, Verdict::Error);
    EXPECT_FALSE(*started);
}

}  // namespace
