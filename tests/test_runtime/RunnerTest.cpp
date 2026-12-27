// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The runner program of a generated suite in the C++ runtime
// (docs/SCE_TTCN3_LANE.md §4; test/Runner.h): the command line every
// backend's runner takes. Each case is the twin of the Rust runtime's of the
// same subject, in backends/rust/runtime/src/test/runner.rs, with the same
// lines and the same refusals. What a module parameter's value given on it is
// judged by is in ModuleParametersTest.cpp, what it says of a run is held here
// over runs written by hand, and the program run whole, over a generated suite,
// is
// tests/integration/ARunnerProgramWritesTheLogOfEachTraceTest.cpp.

#include <gtest/gtest.h>

#include <filesystem>
#include <fstream>
#include <optional>
#include <sstream>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include "ScriptedComponents.h"
#include "saved/SavedJson.h"
#include "test/Failure.h"
#include "test/ModuleParameters.h"
#include "test/Runner.h"
#include "test/Suite.h"
#include "test/TestCaseRun.h"
#include "test/Verdict.h"

namespace {

using SCE::Test::Runner::RunnerOptions;

/// The text given for the module parameter @p id on the command line of
/// @p options, empty where none is.
std::string textGiven(const RunnerOptions &options, const std::string &id) {
    const auto given = options.moduleParameters.canonicalOf(id, SCE::Test::ParameterType::Text{8});
    return given ? SCE::Saved::writeCanonical(*given) : "";
}

/// The reason @p read refuses with, which it must.
template <typename Read> std::string refusal(Read read) {
    try {
        read();
    } catch (const std::invalid_argument &refused) {
        return refused.what();
    }
    ADD_FAILURE() << "the line is read where it should be refused";
    return "";
}

/// The command line every backend's runner takes.
TEST(TheRunner, ReadsTheCommandLineAsEveryRunnerReadsIt) {
    const RunnerOptions options =
        RunnerOptions::parse({"--trace-dir", "traces", "--log-dir", "logs", "--record-dir", "records", "--world",
                              "ptcs,guard", "--module-parameter", "job=9", "--module-parameter", "label=a=b"});
    EXPECT_EQ(options.traceDir.string(), "traces");
    EXPECT_EQ(options.logDir.string(), "logs");
    ASSERT_TRUE(options.recordDir.has_value());
    EXPECT_EQ(options.recordDir->string(), "records");
    EXPECT_EQ(options.world, (SCE::Test::Features{"ptcs", "guard"}));
    EXPECT_EQ(options.moduleParameters.names(), (std::vector<std::string>{"job", "label"}));
    EXPECT_EQ(textGiven(options, "job"), "\"9\"");
    EXPECT_EQ(textGiven(options, "label"), "\"a=b\"") << "the value begins after the first '='";
    const RunnerOptions bare = RunnerOptions::parse({"--log-dir", "l", "--trace-dir", "t"});
    EXPECT_TRUE(bare.world.empty());
    EXPECT_FALSE(bare.recordDir.has_value()) << "no record is asked for";
    const std::vector<std::pair<std::vector<std::string>, std::string>> refused = {
        {{"--log-dir", "l"}, "--trace-dir is not given"},
        {{"--trace-dir", "t"}, "--log-dir is not given"},
        {{"--trace-dir", "t", "--log-dir", "l", "--trace-dir", "u"}, "--trace-dir is given twice"},
        {{"--trace-dir", "t", "--log-dir", "l", "--record-dir", "r", "--record-dir", "s"},
         "--record-dir is given twice"},
        {{"--trace-dir", "t", "--log-dir", "l", "--seed", "1"}, "--seed is no option"},
        {{"--trace-dir"}, "--trace-dir is given no value"},
        {{"--trace-dir", "t", "--log-dir", "l", "--record-dir"}, "--record-dir is given no value"},
        {{"--trace-dir", "t", "--log-dir", "l", "--module-parameter", "0A0B"},
         "what --module-parameter is given is not <id>=<value>"},
        {{"--trace-dir", "t", "--log-dir", "l", "--module-parameter", "job=1", "--module-parameter", "job=2"},
         "'job' is given twice"},
        // The command line of a test manager is that one word and no other.
        {{"--managed"}, "--managed stands alone on the command line"},
        {{"--trace-dir", "t", "--log-dir", "l", "--managed"}, "--managed stands alone on the command line"},
    };
    for (const auto &[line, why] : refused) {
        const std::string reason = refusal([&line = line] { (void)RunnerOptions::parse(line); });
        EXPECT_NE(reason.find(why), std::string::npos) << why << ": " << reason;
        EXPECT_EQ(reason.find("0A0B"), std::string::npos) << "what may be a secret's value is not repeated: " << reason;
    }
}

/// A directory for a test's files, which @p name keeps apart from every other
/// test's, made empty and removed at the end of the test.
class Scratch {
public:
    explicit Scratch(const std::string &name)
        : path(std::filesystem::temp_directory_path() / ("sce-cpp-runner-test-" + name)) {
        std::filesystem::remove_all(path);
        std::filesystem::create_directories(path);
    }

    ~Scratch() {
        std::error_code ignored;
        std::filesystem::remove_all(path, ignored);
    }

    Scratch(const Scratch &) = delete;
    Scratch &operator=(const Scratch &) = delete;

    const std::filesystem::path path;
};

/// The bytes of the file at @p path.
std::string bytesOf(const std::filesystem::path &path) {
    std::ifstream in(path, std::ios::binary);
    std::ostringstream text;
    text << in.rdbuf();
    return text.str();
}

/// Writes @p text as the file at @p path.
void put(const std::filesystem::path &path, const std::string &text) {
    std::ofstream(path, std::ios::binary) << text;
}

/// docs/SCE_TTCN3_LANE.md §4, docs/adr/0247, D6: a test case whose trace is not
/// given has no verdict: the runner says why, prints no line for it, writes no log
/// of it, takes away the one an earlier run left, which is not this run's, and
/// ends with 2. The test cases after it are run and have theirs.
TEST(TheRunner, ATestCaseWithNoVerdictHasNoLineAndNoLogAndEndsTheProgramWithTwo) {
    using SCE::Test::Verdict;
    SCE::Test::Suite suite;
    suite.name = "half_traced";
    for (const char *name : {"untraced", "traced"}) {
        suite.executes.push_back(
            SCE::Test::Execute{ScriptedComponents::endsWith(name, "Only", Verdict::Fail), std::nullopt, nullptr});
    }
    const Scratch scratch("no-verdict");
    const std::filesystem::path logs = scratch.path / "logs";
    std::filesystem::create_directories(logs);
    put(logs / "untraced.log.json", "the log of an earlier run");
    put(scratch.path / "traced.json",
        "{\"inputs\":[],\"schema\":\"sce-test-trace.v1\",\"suite\":\"half_traced\",\"test_case\":\"traced\"}");
    std::ostringstream out;
    std::ostringstream err;
    EXPECT_EQ(
        SCE::Test::Runner::main(suite, {"--trace-dir", scratch.path.string(), "--log-dir", logs.string()}, out, err),
        2);
    EXPECT_EQ(out.str(), "traced fail\n") << "a verdict that is no pass is a verdict";
    EXPECT_EQ(err.str().rfind("untraced: trace-unfit: the trace is refused: ", 0), 0u) << err.str();
    EXPECT_NE(err.str().find("untraced.json is not read: "), std::string::npos) << err.str();
    EXPECT_FALSE(std::filesystem::exists(logs / "untraced.log.json"));
    EXPECT_TRUE(std::filesystem::exists(logs / "traced.log.json"));

    put(scratch.path / "untraced.json", "{\"inputs\":[],\"schema\":\"sce-test-trace.v1\",\"suite\":\"half_traced\","
                                        "\"test_case\":\"untraced\"}");
    std::ostringstream every;
    std::ostringstream nothing;
    EXPECT_EQ(SCE::Test::Runner::main(suite, {"--trace-dir", scratch.path.string(), "--log-dir", logs.string()}, every,
                                      nothing),
              0)
        << "every test case has a verdict, whatever it is: " << nothing.str();
    EXPECT_EQ(every.str(), "untraced fail\ntraced fail\n");
}

/// docs/SCE_TTCN3_LANE.md §4: a test case whose trace was not played has no record
/// either, and the one an earlier run left is taken away. Where the records go to
/// the directory of the traces, however it is written, what stands there under the
/// test case's name is the trace that was refused, and it stays.
TEST(TheRunner, ATraceThatIsNotPlayedLeavesNoRecordAndIsItselfLeft) {
    using SCE::Test::Verdict;
    SCE::Test::Suite suite;
    suite.name = "half_played";
    for (const char *name : {"refused", "played"}) {
        suite.executes.push_back(
            SCE::Test::Execute{ScriptedComponents::endsWith(name, "Only", Verdict::Pass), std::nullopt, nullptr});
    }
    const std::string refusedTrace = "{\"no\":\"trace\"}\n";
    for (const bool amongTheTraces : {false, true}) {
        const Scratch scratch("not-played");
        const std::filesystem::path traces = scratch.path / "traces";
        const std::filesystem::path records = amongTheTraces ? traces / "." : scratch.path / "records";
        const std::filesystem::path logs = scratch.path / "logs";
        for (const std::filesystem::path &dir : {traces, records}) {
            std::filesystem::create_directories(dir);
        }
        put(records / "refused.json", "the record of an earlier run");
        put(traces / "refused.json", refusedTrace);
        put(traces / "played.json",
            "{\"inputs\":[],\"schema\":\"sce-test-trace.v1\",\"suite\":\"half_played\",\"test_case\":\"played\"}");
        std::ostringstream out;
        std::ostringstream err;
        EXPECT_EQ(SCE::Test::Runner::main(
                      suite,
                      {"--trace-dir", traces.string(), "--log-dir", logs.string(), "--record-dir", records.string()},
                      out, err),
                  2);
        EXPECT_EQ(out.str(), "played pass\n") << err.str();
        EXPECT_EQ(bytesOf(records / "played.json"),
                  "{\"inputs\":[],\"outputs\":[],\"schema\":\"sce-test-trace.v1\",\"suite\":\"half_played\","
                  "\"test_case\":\"played\"}")
            << "a run that sends nothing says so";
        EXPECT_EQ(bytesOf(traces / "refused.json"), refusedTrace) << "a trace is never removed";
        EXPECT_EQ(std::filesystem::exists(records / "refused.json"), amongTheTraces);
    }
}

/// A directory that cannot be made ends the program with 2, naming it, before
/// anything is written.
TEST(TheRunner, ARecordDirectoryThatCannotBeMadeEndsTheProgramWithTwo) {
    SCE::Test::Suite suite;
    suite.name = "one_case";
    suite.executes.push_back(SCE::Test::Execute{ScriptedComponents::endsWith("only", "Only", SCE::Test::Verdict::Pass),
                                                std::nullopt, nullptr});
    const Scratch scratch("no-record-dir");
    put(scratch.path / "only.json",
        "{\"inputs\":[],\"schema\":\"sce-test-trace.v1\",\"suite\":\"one_case\",\"test_case\":\"only\"}");
    put(scratch.path / "taken", "a file");
    const std::filesystem::path logs = scratch.path / "logs";
    const std::filesystem::path records = scratch.path / "taken" / "records";
    std::ostringstream out;
    std::ostringstream err;
    EXPECT_EQ(SCE::Test::Runner::main(
                  suite,
                  {"--trace-dir", scratch.path.string(), "--log-dir", logs.string(), "--record-dir", records.string()},
                  out, err),
              2);
    EXPECT_EQ(err.str().rfind(records.string() + " is not made: ", 0), 0u) << err.str();
    EXPECT_EQ(out.str(), "");
    EXPECT_FALSE(std::filesystem::exists(logs / "only.log.json"));
}

/// What the runner says of a run that has no verdict: that it was stopped, or what
/// failed, with what failed as the adapter was closed on a line of its own.
TEST(TheRunner, SaysWhyARunHasNoVerdict) {
    using SCE::Test::AdapterFailure;
    using SCE::Test::RunFailure;
    const Scratch scratch("why");
    const auto said = [&scratch](SCE::Test::TestCaseEnd end) {
        std::ostringstream out;
        std::ostringstream err;
        RunnerOptions options;
        options.logDir = scratch.path;
        const SCE::Test::RecordedCase recorded{SCE::Test::CaseResult{"a_case", std::move(end)}, std::nullopt};
        EXPECT_FALSE(SCE::Test::Runner::report("a_suite", options, recorded, out, err));
        EXPECT_EQ(out.str(), "");
        return err.str();
    };
    EXPECT_EQ(said(SCE::Test::StoppedRun{}), "a_case: the run was stopped\n");
    SCE::Test::FailedRun run{
        0, {}, {}, RunFailure{AdapterFailure::UpperTesterLost, std::nullopt, "it hung up"}, std::nullopt};
    EXPECT_EQ(said(run), "a_case: upper-tester-lost: it hung up\n");
    run.closeFailure = RunFailure{AdapterFailure::RecorderFailed, std::string("sut"), "the disk is full"};
    EXPECT_EQ(said(run), "a_case: upper-tester-lost: it hung up\n"
                         "a_case: as the adapter was closed: recorder-failed: system port 'sut': the disk is full\n");
}

}  // namespace
