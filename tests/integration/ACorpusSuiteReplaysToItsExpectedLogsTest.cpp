// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/SCE_TTCN3_LANE.md §12, §13.1 S2: every trace of a suite of the corpus
// replays, through the suite's runner (SCE::Test::Runner::main, the program of
// §4 run in the process), to its expected log, byte for byte. The suites are
// the headers sce-codegen writes for static_datamodel_generated_cpp_test
// (tests/CMakeLists.txt); runtime_suite's own traces are replayed by
// ATestSuiteRunsEndToEndTest.cpp, beside the rest of what that suite is held to.
//
// The expected logs are the files every backend is held to, the canonical logs
// a reviewed run of the Rust runner wrote. Given `--record-dir`, the runner also
// writes the record of each run, the trace of what crossed its system adapter
// (docs/adr/0102, section 3, C-8), which is its expected record byte for byte;
// the records, replayed, are the same runs, so they write the same logs. Each test is the twin of the Rust
// case of the same name in
// backends/rust/suite-runners/tests/the_corpus_replays_to_its_expected_logs.rs.

#include <gtest/gtest.h>

#include <filesystem>
#include <optional>
#include <sstream>
#include <string>
#include <vector>

#include "boundary_suite.h"
#include "cookie_suite.h"
#include "instant_suite.h"
#include "integration/RuntimeSuiteExpectedLogs.h"
#include "job_suite.h"
#include "keepalive_suite.h"
#include "limits_suite.h"
#include "nested_suite.h"
#include "orders_suite.h"
#include "test/Runner.h"
#include "test/Suite.h"

namespace {

using RuntimeSuiteExpectedLogs::expectEachIsExpected;

/// The directory of the runs of @p suite: its `traces/`, `expected_logs/` and
/// `expected_records/`.
std::filesystem::path runsDir(const std::string &suite) {
    return std::filesystem::path(SCE_PROJECT_ROOT) / "sce-build/tests/fixtures/test_profile/runs" / suite;
}

/// A suite of the corpus and how its runner is run over its traces.
struct Replayed {
    /// The suite's unit name, which names the directory of its runs.
    std::string name;
    /// The suite's table, which the runner runs.
    SCE::Test::Suite suite;
    /// The world that selects every test case, as `--world` takes it.
    std::string world;
    /// What the runner prints: each test case its world selects, in the
    /// suite's order, with its verdict.
    std::string verdicts;
};

/// The directory this test writes @p what of the runs of @p replayed to, which is
/// not there yet.
std::filesystem::path outDir(const Replayed &replayed, const std::string &what) {
    const std::filesystem::path dir =
        std::filesystem::temp_directory_path() / ("sce-cpp-corpus-runner-" + replayed.name + "-" + what);
    std::filesystem::remove_all(dir);
    return dir;
}

/// Runs the suite's runner over every trace of @p traces, in the world that selects
/// every test case, writing its logs to @p logs and, where @p records is given, its
/// records there, and holds what it prints to the verdicts it expects.
void runRunner(const Replayed &replayed, const std::filesystem::path &traces, const std::filesystem::path &logs,
               const std::optional<std::filesystem::path> &records) {
    std::vector<std::string> args;
    const auto give = [&args](const char *option, const std::string &value) {
        args.push_back(option);
        args.push_back(value);
    };
    give("--trace-dir", traces.string());
    give("--log-dir", logs.string());
    give("--world", replayed.world);
    if (records) {
        give("--record-dir", records->string());
    }
    std::ostringstream printed;
    std::ostringstream refused;
    ASSERT_EQ(SCE::Test::Runner::main(replayed.suite, args, printed, refused), 0) << refused.str();
    EXPECT_EQ(printed.str(), replayed.verdicts) << refused.str();
}

/// Runs the suite's runner over every trace of its directory, and holds every log
/// it writes to its expected log and every record to its expected record
/// (docs/adr/0102, C-8), and each set to the set expected. Then replays the records
/// it wrote, which write the same logs again.
void replays(const Replayed &replayed) {
    const std::filesystem::path runs = runsDir(replayed.name);
    const std::filesystem::path logs = outDir(replayed, "logs");
    const std::filesystem::path records = outDir(replayed, "records");
    ASSERT_NO_FATAL_FAILURE(runRunner(replayed, runs / "traces", logs, records));
    expectEachIsExpected(logs, ".log.json", runs / "expected_logs", "log");
    expectEachIsExpected(records, ".json", runs / "expected_records", "record");
    const std::filesystem::path replayedLogs = outDir(replayed, "replayed");
    ASSERT_NO_FATAL_FAILURE(runRunner(replayed, records, replayedLogs, std::nullopt));
    expectEachIsExpected(replayedLogs, ".log.json", runs / "expected_logs", "log");
    for (const std::filesystem::path &dir : {logs, records, replayedLogs}) {
        std::filesystem::remove_all(dir);
    }
}

/// docs/SCE_TTCN3_LANE.md §12.2: signed and 64-bit integers in a message, the
/// verdicts `fail` and `none`, the two ways to `error` a document leads a run
/// to, a test case that can never end and a dynamic error, and a branch taken
/// before the states it leaves log their exits (docs/SCE_TEST_PROFILE.md §4.4).
TEST(TheCorpus, TheBoundarySuiteReplaysToItsExpectedLogs) {
    replays(Replayed{"boundary_suite", SCE::Generated::BoundarySuite::suite(), "",
                     "exchanges_signed_numbers pass\nanswers_another_job fail\nsets_no_verdict none\n"
                     "never_ends error\nsends_to_a_removed_ptc error\ntakes_before_its_exits pass\n"});
}

/// docs/SCE_TEST_PROFILE.md §11.8: a status every matcher of `every_matcher`
/// accepts, at 1 ms, which the tester's branch reads as a composed message;
/// the helper is told and passes, and the tester settles for the duration its
/// start gives and passes at 501 ms.
TEST(TheCorpus, TheJobSuiteReplaysToItsExpectedLogs) {
    replays(
        Replayed{"job_suite", SCE::Generated::JobSuite::suite(), "job-timeout,job-retry", "completes_in_time pass\n"});
}

/// docs/adr/0242, D7 to D9: a send past a queue's capacity, an instant past its
/// test case's rounds, and `error.execution` raised by an `<assign>` and by a
/// `cond` of a component, each ending its test case with `error`.
TEST(TheCorpus, TheLimitsSuiteReplaysToItsExpectedLogs) {
    replays(Replayed{"limits_suite", SCE::Generated::LimitsSuite::suite(), "",
                     "fills_a_queue error\nbounces_past_the_rounds error\noverflows_in_an_assign error\n"
                     "overflows_in_a_cond error\n"});
}

/// docs/adr/0242, D10: a message of the system under test at the instant a
/// timer expires, taken by the branch written first, and a guard that falls there
/// before anything is delivered.
TEST(TheCorpus, TheInstantSuiteReplaysToItsExpectedLogs) {
    replays(Replayed{"instant_suite", SCE::Generated::InstantSuite::suite(), "",
                     "takes_the_message_written_first pass\ntakes_the_expiry_written_first fail\n"
                     "guard_falls_at_that_instant error\n"});
}

/// docs/SCE_TEST_PROFILE.md §9.5: an order of two lines, a customer and a card,
/// which `order_placed_match` accepts over its union, its list of records and
/// its template references, at 1 ms.
TEST(TheCorpus, TheOrdersSuiteReplaysToItsExpectedLogs) {
    replays(Replayed{"orders_suite", SCE::Generated::OrdersSuite::suite(), "", "orders_case pass\n"});
}

/// docs/SCE_TEST_PROFILE.md §4.5 (P5), §4.7 (P7): an order at 100 ms, which the
/// atomic state's own targetless branch takes before its ancestor's, and one at
/// 500 ms, which the ancestor's internal branch takes, restarting the running
/// timer; the inner timer then runs out twice and the tester passes at 1250 ms.
TEST(TheCorpus, TheNestedSuiteReplaysToItsExpectedLogs) {
    replays(Replayed{"nested_suite", SCE::Generated::NestedSuite::suite(), "", "nested_case pass\n"});
}

/// docs/SCE_TEST_PROFILE.md §11.4, §11.5: a batch whose second chunk is an initiation,
/// whose cookie the tester stores by a value redirect and sends back with its
/// octet at the index 1 replaced, passing at 2 ms; and a cookie of one octet, too
/// short for the replacement, a dynamic error of the send (§5.2, P13).
TEST(TheCorpus, TheCookieSuiteReplaysToItsExpectedLogs) {
    replays(Replayed{"cookie_suite", SCE::Generated::CookieSuite::suite(), "",
                     "echoes_the_cookie pass\nmeets_a_short_cookie error\n"});
}

/// docs/SCE_TEST_PROFILE.md §4.7: timers started for durations computed from the
/// module parameters, a third of a lease of 10 s (3333333 us, the exact fraction
/// truncated once) and half as long again as it, passing at 18333333 us; a
/// division by zero and a negative duration, dynamic errors (§5.2, P13).
TEST(TheCorpus, TheKeepaliveSuiteReplaysToItsExpectedLogs) {
    replays(Replayed{"keepalive_suite", SCE::Generated::KeepaliveSuite::suite(), "",
                     "keeps_alive pass\ndivides_by_zero error\nmeets_a_negative_duration error\n"});
}

}  // namespace
