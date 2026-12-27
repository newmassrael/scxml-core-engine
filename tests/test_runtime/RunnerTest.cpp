// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The runner program of a generated suite in the C++ runtime
// (docs/SCE_TTCN3_LANE.md §4; test/Runner.h): the command line every
// backend's runner takes. Each case is the twin of the Rust runtime's of the
// same subject, in backends/rust/runtime/src/test/runner.rs, with the same
// lines and the same refusals. What a module parameter's value given on it is
// judged by is in ModuleParametersTest.cpp, and the program run whole, over a
// generated suite, is
// tests/integration/ARunnerProgramWritesTheLogOfEachTraceTest.cpp.

#include <gtest/gtest.h>

#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include "saved/SavedJson.h"
#include "test/ModuleParameters.h"
#include "test/Runner.h"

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
        RunnerOptions::parse({"--trace-dir", "traces", "--log-dir", "logs", "--world", "ptcs,guard",
                              "--module-parameter", "job=9", "--module-parameter", "label=a=b"});
    EXPECT_EQ(options.traceDir.string(), "traces");
    EXPECT_EQ(options.logDir.string(), "logs");
    EXPECT_EQ(options.world, (SCE::Test::Features{"ptcs", "guard"}));
    EXPECT_EQ(options.moduleParameters.names(), (std::vector<std::string>{"job", "label"}));
    EXPECT_EQ(textGiven(options, "job"), "\"9\"");
    EXPECT_EQ(textGiven(options, "label"), "\"a=b\"") << "the value begins after the first '='";
    const RunnerOptions bare = RunnerOptions::parse({"--log-dir", "l", "--trace-dir", "t"});
    EXPECT_TRUE(bare.world.empty());
    const std::vector<std::pair<std::vector<std::string>, std::string>> refused = {
        {{"--log-dir", "l"}, "--trace-dir is not given"},
        {{"--trace-dir", "t"}, "--log-dir is not given"},
        {{"--trace-dir", "t", "--log-dir", "l", "--trace-dir", "u"}, "--trace-dir is given twice"},
        {{"--trace-dir", "t", "--log-dir", "l", "--seed", "1"}, "--seed is no option"},
        {{"--trace-dir"}, "--trace-dir is given no value"},
        {{"--trace-dir", "t", "--log-dir", "l", "--module-parameter", "0A0B"},
         "what --module-parameter is given is not <id>=<value>"},
        {{"--trace-dir", "t", "--log-dir", "l", "--module-parameter", "job=1", "--module-parameter", "job=2"},
         "'job' is given twice"},
    };
    for (const auto &[line, why] : refused) {
        const std::string reason = refusal([&line = line] { (void)RunnerOptions::parse(line); });
        EXPECT_NE(reason.find(why), std::string::npos) << why << ": " << reason;
        EXPECT_EQ(reason.find("0A0B"), std::string::npos) << "what may be a secret's value is not repeated: " << reason;
    }
}

}  // namespace
