// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The clock an adapter of a real link keeps (test/RealClock.h; docs/adr/0247,
// D10), and what a clock says of itself (test/Clock.h). Each case is the twin of
// the Rust runtime's of the same subject, in
// backends/rust/runtime/src/test/real_clock.rs.

#include <gtest/gtest.h>

#include <chrono>
#include <cstdint>
#include <limits>
#include <optional>
#include <thread>

#include "test/Clock.h"
#include "test/Port.h"
#include "test/RealClock.h"

namespace {

using SCE::Test::Clock;
using SCE::Test::Instant;
using SCE::Test::RealClock;
using std::chrono::steady_clock;

/// A clock says whether it is the run's own or the machine's, and of the second
/// the UTC its zero stands at.
TEST(AClock, SaysWhatMovesIt) {
    EXPECT_FALSE(Clock::virtualTime().utcUs().has_value());
    EXPECT_EQ(Clock::real(7).utcUs(), std::optional<std::uint64_t>(7));
    EXPECT_TRUE(Clock::virtualTime() == Clock::virtualTime());
    EXPECT_FALSE(Clock::virtualTime() == Clock::real(0)) << "a real clock of the UTC 0 is a real one";
    EXPECT_FALSE(Clock::real(1) == Clock::real(2));
}

/// A clock counts from its zero in microseconds, and says how long an instant
/// still is.
TEST(ARealClock, CountsFromItsZero) {
    const steady_clock::time_point zero = steady_clock::now() - std::chrono::seconds(1);
    const RealClock clock = RealClock::fromReadings(zero, 7);
    EXPECT_TRUE(clock.clock() == Clock::real(7));
    const RealClock copy = clock;
    const Instant before = clock.now();
    const Instant after = copy.now();
    EXPECT_LE(1000000, before);
    EXPECT_LE(before, after);
    EXPECT_TRUE(clock.leftUntil(before) == steady_clock::duration::zero()) << "it has come";
    EXPECT_TRUE(clock.leftUntil(-1) == steady_clock::duration::zero());
    EXPECT_TRUE(clock.timeOf(0) == zero);
    EXPECT_TRUE(clock.timeOf(-1) == zero) << "no instant is before the start";
    EXPECT_TRUE(clock.timeOf(5) == zero + std::chrono::microseconds(5));
    // The guard and the timers of a test case may be the longest there are.
    EXPECT_TRUE(clock.timeOf(std::numeric_limits<Instant>::max()) == steady_clock::time_point::max())
        << "an instant past what the clock counts to is its last";
}

/// A wait until the reading of an instant ends no earlier than the instant: what
/// is less than a microsecond is not cut off.
TEST(ARealClock, IsAtAnInstantOnceItsReadingIsWaitedFor) {
    const RealClock clock = RealClock::start();
    const Instant at = clock.now() + 2000;
    std::this_thread::sleep_until(clock.timeOf(at));
    EXPECT_GE(clock.now(), at);
    const Instant next = clock.now() + 2000;
    std::this_thread::sleep_for(clock.leftUntil(next));
    EXPECT_GE(clock.now(), next);
}

/// A clock that is started reads the UTC of its zero from the wall clock.
TEST(ARealClock, HasTheUtcOfItsZeroWhereItIsStarted) {
    const auto utc = [] {
        return static_cast<std::uint64_t>(
            std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::system_clock::now().time_since_epoch())
                .count());
    };
    const std::uint64_t before = utc();
    const std::optional<std::uint64_t> started = RealClock::start().clock().utcUs();
    const std::uint64_t after = utc();
    ASSERT_TRUE(started.has_value()) << "a real clock says it is one";
    EXPECT_LE(before, *started);
    EXPECT_LE(*started, after);
}

}  // namespace
