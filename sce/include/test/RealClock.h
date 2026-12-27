// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The clock an adapter of a real link keeps (docs/adr/0247, D10). The Rust
// sibling is `sce_rust_runtime::test::RealClock`.

#ifndef SCE_CPP_TEST_REAL_CLOCK_H
#define SCE_CPP_TEST_REAL_CLOCK_H

#include <algorithm>
#include <chrono>
#include <cstdint>

#include "test/Clock.h"
#include "test/Port.h"

namespace SCE::Test {

/**
 * @brief The clock an adapter of a real link keeps, so that none writes it again
 *
 * A copy is the same clock, which a thread that receives stamps its arrivals
 * with. It is started in SystemAdapter::start(), which answers its clock().
 */
class RealClock {
public:
    /// Reads the monotonic clock, whose reading is `NOW` = 0, and directly after
    /// it the wall clock.
    ///
    /// A wall clock that stands before 1970 is taken to stand at its start: no
    /// recording it would be laid beside is dated earlier.
    static RealClock start() {
        const std::chrono::steady_clock::time_point zero = std::chrono::steady_clock::now();
        const std::int64_t utc =
            std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::system_clock::now().time_since_epoch())
                .count();
        return fromReadings(zero, static_cast<std::uint64_t>(std::max<std::int64_t>(utc, 0)));
    }

    /// The same clock from two readings its owner has already taken: @p zero of
    /// the monotonic clock, which is `NOW` = 0, and @p utcUs, the UTC of that
    /// moment in microseconds since 1970-01-01T00:00:00Z.
    static RealClock fromReadings(std::chrono::steady_clock::time_point zero, std::uint64_t utcUs) {
        return RealClock(zero, utcUs);
    }

    /// What the adapter's SystemAdapter::start() answers.
    Clock clock() const {
        return Clock::real(utcUs_);
    }

    /// `NOW`: the instant of an input that has just arrived.
    Instant now() const {
        return std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now() - zero_).count();
    }

    /// The reading of the monotonic clock at which `NOW` is @p at: what a wait of
    /// the standard library is given to wait until, `wait_until` of a condition
    /// variable among them. Waited out, `NOW` is at @p at or after it, and never
    /// the microsecond before. The last reading of the clock where @p at is past
    /// what it counts to, and its zero where @p at is negative.
    std::chrono::steady_clock::time_point timeOf(Instant at) const {
        using Reading = std::chrono::steady_clock::duration;
        const std::chrono::microseconds counted =
            std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::time_point::max() - zero_);
        if (at >= counted.count()) {
            return std::chrono::steady_clock::time_point::max();
        }
        return zero_ + std::chrono::ceil<Reading>(std::chrono::microseconds(std::max<Instant>(at, 0)));
    }

    /// How long a wait for @p at still is, and nothing where it has come: what a
    /// call that takes a time in milliseconds is given, rounded up.
    std::chrono::steady_clock::duration leftUntil(Instant at) const {
        return std::max(timeOf(at) - std::chrono::steady_clock::now(), std::chrono::steady_clock::duration::zero());
    }

private:
    RealClock(std::chrono::steady_clock::time_point zero, std::uint64_t utcUs) : zero_(zero), utcUs_(utcUs) {}

    /// The reading of the monotonic clock that is `NOW` = 0.
    std::chrono::steady_clock::time_point zero_;
    std::uint64_t utcUs_;
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_REAL_CLOCK_H
