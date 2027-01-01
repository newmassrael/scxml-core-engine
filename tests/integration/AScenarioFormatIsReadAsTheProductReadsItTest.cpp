// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C++ reader of a replay scenario (sce/include/scenario/Format.h, docs/adr/0254, D4) answers the
// cases the product's reader answers (sce-build/tests/fixtures/scenario_format/cases.json) as it does
// (sce-build/tests/the_cpp_scenario_reader_is_held_to_the_format.rs holds that one to them), and finds
// nothing wrong in any committed scenario of a machine.

#include "scenario/Format.h"

#include <algorithm>
#include <cstddef>
#include <filesystem>
#include <fstream>
#include <sstream>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include <gtest/gtest.h>

#ifndef SCE_PROJECT_ROOT
#error "SCE_PROJECT_ROOT names the repository root; the build defines it"
#endif

namespace {

using json = ::SCE::Scenario::json;
using Answer = std::vector<std::pair<std::string, std::string>>;

std::string textOf(const std::filesystem::path &path) {
    std::ifstream in(path);
    EXPECT_TRUE(in.is_open()) << "not readable: " << path;
    std::ostringstream text;
    text << in.rdbuf();
    return text.str();
}

json corpus() {
    return json::parse(
        textOf(std::filesystem::path(SCE_PROJECT_ROOT) / "sce-build/tests/fixtures/scenario_format/cases.json"));
}

Answer answer(const json &scenario) {
    Answer found;
    for (const auto &problem : ::SCE::Scenario::problems(scenario)) {
        found.emplace_back(problem.path, problem.code);
    }
    std::sort(found.begin(), found.end());
    return found;
}

// Red if a rule of the C++ reader parts from the product's: a case refused for another reason, or
// at another place, or one it lets through.
TEST(ScenarioFormat, AnswersTheSharedCasesAsTheProductDoes) {
    const json shared = corpus();
    ASSERT_FALSE(shared.at("cases").empty());
    for (const auto &scenario : shared.at("cases")) {
        Answer want;
        for (const auto &problem : scenario.at("problems")) {
            want.emplace_back(problem.at(0).get<std::string>(), problem.at(1).get<std::string>());
        }
        std::sort(want.begin(), want.end());
        EXPECT_EQ(answer(scenario.at("scenario")), want) << scenario.at("name");
    }
}

// Red if the reader takes a text that states a key twice, or one that is not JSON.
TEST(ScenarioFormat, RefusesTheTextsNoReaderTakes) {
    const json shared = corpus();
    ASSERT_FALSE(shared.at("refused_texts").empty());
    for (const auto &refused : shared.at("refused_texts")) {
        const auto text = refused.at("text").get<std::string>();
        EXPECT_ANY_THROW(static_cast<void>(::SCE::Scenario::parse(text))) << refused.at("name");
    }
}

// Red if the reader refuses a scenario the product takes.
TEST(ScenarioFormat, FindsNothingWrongInACommittedScenario) {
    const auto directory =
        std::filesystem::path(SCE_PROJECT_ROOT) / "sce-build/tests/fixtures/static_datamodel/scenarios";
    std::size_t read = 0;
    for (const auto &entry : std::filesystem::directory_iterator(directory)) {
        if (entry.path().extension() != ".json") {
            continue;
        }
        ++read;
        const json scenario = ::SCE::Scenario::parse(textOf(entry.path()));
        EXPECT_FALSE(::SCE::Scenario::isHostFeatures(scenario)) << entry.path();
        EXPECT_EQ(answer(scenario), Answer{}) << entry.path();
    }
    EXPECT_GE(read, 80u) << "a test that read none would pass";
}

}  // namespace
