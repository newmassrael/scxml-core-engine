// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// W3C SCXML 3.11 and 3.10: what a C++ machine's run store answers of its
// configuration and of what its histories recorded.
//
// The store holds each as a bit for each state, which the engine's procedures
// write; a host, a trace and a save ask it for the states. It answers them in
// document order, in a list that holds them in itself with room for every state
// of the document (docs/adr/0086, section 16.12), so what it answers fits
// whatever the configuration is.

#include "static/EngineRunStore.h"
#include "sce/forge/inline_list.h"
#include "gtest/gtest.h"

#include <array>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <type_traits>
#include <utility>
#include <vector>

namespace SCE {
namespace {

/// The states of a document of seventy, each by its id: more than one word of the
/// store holds.
enum class S : std::uint8_t {};

constexpr std::size_t kStateCount = 70U;

using RunStore = Static::EngineRunStore<kStateCount, 2>;

/// Of what an answer is made, for a comparison that says which states it holds.
std::vector<S> listed(const RunStore::States<S> &states) {
    return std::vector<S>(states.begin(), states.end());
}

static_assert(std::is_same<RunStore::States<S>, Forge::InlineList<S, kStateCount>>::value,
              "an answer has room for every state of the document");
static_assert(std::is_same<decltype(std::declval<const RunStore &>().states<S>()), RunStore::States<S>>::value,
              "the configuration is answered in one");
static_assert(
    std::is_same<decltype(std::declval<const RunStore &>().record<S>(0U)), std::optional<RunStore::States<S>>>::value,
    "and so is what a history recorded");
static_assert(std::is_trivially_destructible<RunStore::States<S>>::value, "which holds nothing outside itself");

}  // namespace

TEST(EngineRunStore, TheConfigurationIsAnsweredInDocumentOrder) {
    RunStore run;
    EXPECT_TRUE(run.states<S>().empty()) << "a run that has not started stands in nothing";

    const std::array<S, 4> handed{{S{40}, S{0}, S{69}, S{3}}};
    run.enter<S>(handed);
    EXPECT_EQ(listed(run.states<S>()), (std::vector<S>{S{0}, S{3}, S{40}, S{69}}));

    const std::vector<S> next{S{1}};
    run.enter<S>(next);
    EXPECT_EQ(listed(run.states<S>()), next) << "it stands on what it was handed last, and on no more";
}

TEST(EngineRunStore, EveryStateOfTheDocumentFits) {
    std::vector<S> every;
    for (std::size_t id = 0U; id < kStateCount; ++id) {
        every.push_back(static_cast<S>(id));
    }
    RunStore run;
    run.enter<S>(every);
    EXPECT_EQ(listed(run.states<S>()), every);
}

TEST(EngineRunStore, AHistoryAnswersWhatItRecordedAndNothingBeforeItDid) {
    RunStore run;
    EXPECT_FALSE(run.record<S>(0U).has_value()) << "its parent was never exited";

    const std::array<S, 2> recorded{{S{65}, S{2}}};
    run.setRecord<S>(1U, recorded);
    EXPECT_FALSE(run.record<S>(0U).has_value()) << "each history has a record of its own";
    const auto answered = run.record<S>(1U);
    ASSERT_TRUE(answered.has_value());
    EXPECT_EQ(listed(*answered), (std::vector<S>{S{2}, S{65}}));
    EXPECT_TRUE(run.states<S>().empty()) << "what a history recorded is no part of the configuration";

    run.clear();
    EXPECT_FALSE(run.record<S>(1U).has_value()) << "a new run has recorded nothing";
}

TEST(EngineRunStore, ADocumentWithNoHistoryAnswersNoRecord) {
    const Static::EngineRunStore<3, 0> run{};
    EXPECT_FALSE(run.record<S>(0U).has_value());
}

}  // namespace SCE
