// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// sce_forge_runtime — ranged
// An integer held to a range its type declares (docs/adr/0172, D1a): the type a
// host answers an input in when the input declares `sce:range-min` or
// `sce:range-max`, so a value past the range cannot reach the machine. There is
// no public constructor from a number: a value is made by `from`, which answers
// no value for a number outside the range, or by `of`, whose number is a
// constant the build holds to the range. `get` answers the number.

#ifndef SCE_CPP_SCE_FORGE_RANGED_H
#define SCE_CPP_SCE_FORGE_RANGED_H

#include <limits>
#include <optional>
#include <type_traits>

namespace SCE::Forge {

/// A `T` within `[Min, Max]`.
template <typename T, T Min, T Max> class Ranged {
    static_assert(std::is_integral_v<T>, "a ranged value is an integer");
    static_assert(Min <= Max, "a range's lower bound is at most its upper bound");

public:
    /// The least value of the range.
    static constexpr T MIN = Min;
    /// The greatest value of the range.
    static constexpr T MAX = Max;

    /// `value` as a ranged value, or no value for a number outside the range.
    static constexpr std::optional<Ranged> from(T value) noexcept {
        if (!holds(value)) {
            return std::nullopt;
        }
        return Ranged(value);
    }

    /// The constant `Value` as a ranged value; a constant outside the range does
    /// not compile.
    template <T Value> static constexpr Ranged of() noexcept {
        static_assert(holds(Value), "the constant lies outside the range");
        return Ranged(Value);
    }

    /// The number the value holds, within the range.
    constexpr T get() const noexcept {
        return value_;
    }

    friend constexpr bool operator==(Ranged a, Ranged b) noexcept {
        return a.value_ == b.value_;
    }

    friend constexpr bool operator!=(Ranged a, Ranged b) noexcept {
        return a.value_ != b.value_;
    }

private:
    constexpr explicit Ranged(T value) noexcept : value_(value) {}

    // A bound equal to the type's own is no test: a comparison with it would
    // always hold, which a compiler warns of.
    static constexpr bool holds([[maybe_unused]] T value) noexcept {
        bool held = true;
        if constexpr (Min != std::numeric_limits<T>::min()) {
            held = held && value >= Min;
        }
        if constexpr (Max != std::numeric_limits<T>::max()) {
            held = held && value <= Max;
        }
        return held;
    }

    T value_;
};

}  // namespace SCE::Forge

#endif  // SCE_CPP_SCE_FORGE_RANGED_H
