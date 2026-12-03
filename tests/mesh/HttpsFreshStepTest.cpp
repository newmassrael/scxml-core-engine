// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C++ restatement of the freshness step (mesh/transports/HttpsFreshStep.h;
// docs/adr/0181, D6) against tests/mesh_corpora/https_fresh_step_corpus.json, which
// the Rust rules it restates write (backends/rust/mesh/src/https/
// fresh_step_corpus.rs): every case of the corpus, each answered as the Rust
// rule answered it.

#include "mesh/transports/HttpsFreshStep.h"

#include <gtest/gtest.h>
#include <nlohmann/json.hpp>

#include <cstddef>
#include <cstdint>
#include <fstream>
#include <optional>
#include <sstream>
#include <string>

namespace {

namespace Fresh = SCE::Mesh::Https::FreshStep;

/// The corpus, read whole.
nlohmann::json corpus() {
    std::ifstream in(SCE_HTTPS_FRESH_STEP_CORPUS_PATH);
    EXPECT_TRUE(in.is_open()) << SCE_HTTPS_FRESH_STEP_CORPUS_PATH;
    std::stringstream text;
    text << in.rdbuf();
    return nlohmann::json::parse(text.str());
}

/// A step as the corpus writes one: a number, or null for none.
std::optional<std::uint64_t> stepIn(const nlohmann::json &value) {
    if (value.is_null()) {
        return std::nullopt;
    }
    return value.get<std::uint64_t>();
}

/// A Held as the corpus writes one.
Fresh::Held heldIn(const nlohmann::json &value) {
    Fresh::Held held;
    held.step = stepIn(value.at("step"));
    held.generation = value.at("generation").get<std::uint64_t>();
    return held;
}

/// A step as a trace names it.
std::string named(const std::optional<std::uint64_t> &step) {
    return step ? std::to_string(*step) : std::string("none");
}

/// The section `name` of the corpus, which holds cases.
nlohmann::json section(const std::string &name) {
    const nlohmann::json whole = corpus();
    nlohmann::json cases = whole.at(name);
    EXPECT_FALSE(cases.empty()) << "the corpus holds " << name << " cases";
    return cases;
}

TEST(HttpsFreshStep, ANewHeldIsTheOneTheCorpusNames) {
    const nlohmann::json whole = corpus();
    EXPECT_TRUE(Fresh::Held::nothing() == heldIn(whole.at("new")));
}

TEST(HttpsFreshStep, EveryAdmittedCaseIsAnsweredAsTheRustRuleAnswers) {
    const nlohmann::json cases = section("admitted");
    for (const auto &c : cases) {
        const auto present = c.at("present").get<std::uint64_t>();
        const auto step = c.at("step").get<std::uint64_t>();
        EXPECT_EQ(Fresh::admitted(present, step), c.at("taken").get<bool>())
            << "present " << present << ", step " << step;
    }
}

TEST(HttpsFreshStep, EveryGiveIsAnsweredAsTheRustRuleAnswers) {
    const nlohmann::json cases = section("give");
    for (const auto &c : cases) {
        Fresh::Held held = heldIn(c.at("held"));
        const auto made = c.at("step").get<std::uint64_t>();
        const bool other = c.at("other").get<bool>();
        const std::string trace = "held step " + named(held.step) + " generation " + std::to_string(held.generation) +
                                  ", given " + std::to_string(made) + (other ? " other" : " the same");
        EXPECT_EQ(held.give(made, other), c.at("replaced").get<bool>()) << trace;
        EXPECT_TRUE(held == heldIn(c.at("after"))) << trace;
    }
}

TEST(HttpsFreshStep, EverySequenceOfGivesFromNothingEndsAsTheRustRulesEnd) {
    const nlohmann::json cases = section("sequences");
    for (const auto &c : cases) {
        Fresh::Held held = Fresh::Held::nothing();
        const nlohmann::json &gives = c.at("gives");
        const nlohmann::json &answers = c.at("answers");
        ASSERT_EQ(gives.size(), answers.size());
        std::string trace = "gives";
        for (std::size_t i = 0; i < gives.size(); ++i) {
            const auto made = gives.at(i).at(0).get<std::uint64_t>();
            const bool other = gives.at(i).at(1).get<bool>();
            trace += " (" + std::to_string(made) + (other ? ", other)" : ", the same)");
            EXPECT_EQ(held.give(made, other), answers.at(i).get<bool>()) << trace;
        }
        EXPECT_TRUE(held == heldIn(c.at("held"))) << trace;
    }
}

TEST(HttpsFreshStep, EveryAgainAtOnceIsAnsweredAsTheRustRuleAnswers) {
    const nlohmann::json cases = section("again_at_once");
    for (const auto &c : cases) {
        Fresh::Held held;
        held.step = 0;
        held.generation = c.at("generation").get<std::uint64_t>();
        const auto sent = c.at("sent").get<std::uint64_t>();
        EXPECT_EQ(held.againAtOnce(sent), c.at("again").get<bool>())
            << "generation " << held.generation << ", sent " << sent;
    }
}

TEST(HttpsFreshStep, EveryTextNamesTheStepTheRustReadingReads) {
    const nlohmann::json cases = section("values");
    for (const auto &c : cases) {
        const auto text = c.at("text").get<std::string>();
        EXPECT_EQ(named(Fresh::stepOf(text)), named(stepIn(c.at("step")))) << "text \"" << text << "\"";
    }
}

}  // namespace
