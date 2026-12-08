// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A <send> delay is read as one CSS2 time on every engine (ARCHITECTURE.md,
// "Durations (Single Source of Truth)"). The cases live in
// tests/durations/css2_time.json. The Interpreter and the AOT engine share
// SendSchedulingHelper::parseDelayString, so one reader is held to the table
// here for both.

#include "common/SendSchedulingHelper.h"

#include <chrono>
#include <cstdint>
#include <fstream>
#include <gtest/gtest.h>
#include <nlohmann/json.hpp>
#include <optional>
#include <string>

namespace {

// A floor, not an equality: adding a case must not have to touch it, but a
// table that stopped being read must not pass either.
constexpr size_t kTableFloor = 20;

TEST(Durations, ADelayIsReadAsTheOneCss2TimeEveryEngineReads) {
    std::ifstream file(SCE_DURATION_TABLE);
    ASSERT_TRUE(file.is_open()) << "cannot read " << SCE_DURATION_TABLE;
    const auto table = nlohmann::json::parse(file);
    const auto &cases = table.at("cases");
    ASSERT_GE(cases.size(), kTableFloor) << "the table lost cases";
    for (const auto &row : cases) {
        const auto name = row.at("name").get<std::string>();
        const auto text = row.at("text").get<std::string>();
        const auto got = SCE::SendSchedulingHelper::parseDelayString(text);
        if (row.at("us").is_null()) {
            EXPECT_FALSE(got.has_value())
                << name << ": \"" << text << "\" read as " << got->count() << " us, the table says it is not a time";
        } else {
            const auto want = row.at("us").get<int64_t>();
            ASSERT_TRUE(got.has_value()) << name << ": \"" << text << "\" refused, the table says " << want;
            EXPECT_EQ(got->count(), want) << name << ": \"" << text << "\"";
        }
    }
}

// A delay below a millisecond is held as its microseconds, and the scheduler,
// which counts them too, arms the deadline that count after its reading: no
// rounding stands between the delay and its deadline (ARCHITECTURE.md,
// "Durations"; docs/adr/0134).
TEST(Durations, ADeadlineIsItsDelaysOwnMicrosecondsAfterTheReading) {
    using std::chrono::microseconds;
    const auto parsed = SCE::SendSchedulingHelper::parseDelayString("0.3ms");
    ASSERT_TRUE(parsed.has_value());
    EXPECT_EQ(parsed->count(), 300);
    EXPECT_EQ(SCE::SendSchedulingHelper::deadlineUs(0, *parsed), 300u) << "0.3ms was rounded to a millisecond";
    EXPECT_EQ(SCE::SendSchedulingHelper::deadlineUs(1000, microseconds{1500}), 2500u);
    EXPECT_EQ(SCE::SendSchedulingHelper::deadlineUs(1000, microseconds{2000}), 3000u);
    EXPECT_EQ(SCE::SendSchedulingHelper::deadlineUs(1000, microseconds{0}), 1000u);
    EXPECT_EQ(SCE::SendSchedulingHelper::deadlineUs(1000, microseconds{-5}), 1000u) << "a negative delay is none";
    EXPECT_EQ(SCE::SendSchedulingHelper::deadlineUs(UINT64_MAX - 10, microseconds{11}), UINT64_MAX)
        << "a deadline past the clock's largest count wrapped into the past";
    EXPECT_EQ(SCE::SendSchedulingHelper::deadlineUs(UINT64_MAX - 10, microseconds{10}), UINT64_MAX);
}

// A host that sleeps in milliseconds, and a wall clock read in them, are told a
// wait's next whole millisecond: never one that ends before the deadline.
TEST(Durations, AWaitInWholeMillisecondsIsRoundedUp) {
    using std::chrono::microseconds;
    EXPECT_EQ(SCE::SendSchedulingHelper::wholeMsCeil(microseconds{0}).count(), 0);
    EXPECT_EQ(SCE::SendSchedulingHelper::wholeMsCeil(microseconds{1}).count(), 1);
    EXPECT_EQ(SCE::SendSchedulingHelper::wholeMsCeil(microseconds{300}).count(), 1);
    EXPECT_EQ(SCE::SendSchedulingHelper::wholeMsCeil(microseconds{1000}).count(), 1);
    EXPECT_EQ(SCE::SendSchedulingHelper::wholeMsCeil(microseconds{1001}).count(), 2);
}

// A wait held as a count of milliseconds is a thousand microseconds each, and
// one too large for the duration is held at its largest count.
TEST(Durations, ACountOfMillisecondsIsAThousandMicrosecondsEach) {
    using std::chrono::microseconds;
    EXPECT_EQ(SCE::SendSchedulingHelper::microsOfMs(0).count(), 0);
    EXPECT_EQ(SCE::SendSchedulingHelper::microsOfMs(250).count(), 250000);
    EXPECT_EQ(SCE::SendSchedulingHelper::microsOfMs(UINT64_MAX), microseconds::max())
        << "a wait too long to count wrapped into a short one";
}

}  // namespace
