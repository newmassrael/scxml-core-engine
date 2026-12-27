// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What moves `NOW` of a run (docs/SCE_TEST_PROFILE.md §3.3, §12.4;
// docs/adr/0247, D10), as the system adapter that starts it says.

#ifndef SCE_CPP_TEST_CLOCK_H
#define SCE_CPP_TEST_CLOCK_H

#include <cstdint>
#include <optional>

namespace SCE::Test {

/**
 * @brief What moves `NOW` of a run (SystemAdapter::start())
 *
 * It has no default: only the adapter knows whether it waits. The clock a real
 * adapter keeps is a RealClock, which says its Clock::real().
 */
class Clock {
public:
    /// The run itself, which goes to the next instant at which something can
    /// happen.
    static Clock virtualTime() {
        return Clock(std::nullopt);
    }

    /// The monotonic clock of the machine, at its own pace. @p utcUs is the UTC
    /// at which `NOW` was 0, in microseconds since 1970-01-01T00:00:00Z: added
    /// to an instant of the run it lays the instant beside a recording made on
    /// this machine at the same time.
    static Clock real(std::uint64_t utcUs) {
        return Clock(utcUs);
    }

    /// The UTC at which `NOW` of a real clock was 0; none of a virtual one.
    const std::optional<std::uint64_t> &utcUs() const {
        return utcUs_;
    }

    bool operator==(const Clock &other) const {
        return utcUs_ == other.utcUs_;
    }

private:
    explicit Clock(std::optional<std::uint64_t> utcUs) : utcUs_(utcUs) {}

    std::optional<std::uint64_t> utcUs_;
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_CLOCK_H
