// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// sce_forge_runtime — optional
// A value that may be absent (docs/adr/0055) is a `std::optional<T>` on this
// backend: absent is `std::nullopt`, a present value is the `T` it holds, a
// test is `has_value()`, a read the build has proven present is `*x`, and
// `x === y` is the `==` the standard library defines over two optionals, which
// is true of two absent values and of two present values that are equal. What
// the language says beyond those four is here, one helper each:
//
// - `otherwise`: `x ?? d`, which evaluates `d` only when `x` is absent;
// - `mapPresent`: what a present value becomes, an absent one staying absent,
//   which holds a present text to the bound of the place it is written to;
// - `presentText`: a present value as a `<log>` shows it.

#ifndef SCE_CPP_SCE_FORGE_OPTIONAL_H
#define SCE_CPP_SCE_FORGE_OPTIONAL_H

#include <charconv>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

#include "sce/forge/bounded.h"

namespace SCE::Forge {
namespace Detail {

/// Whether `T` is a `std::optional` of something.
template <typename T> struct IsOptional : std::false_type {};

template <typename T> struct IsOptional<std::optional<T>> : std::true_type {};

/// The type `x ?? d` answers where `x` holds a `T`: `T` itself, and the plain
/// text or byte string a machine's or an algorithm's bounded text or byte
/// string holds (`OwnedText`, `OwnedBytes`; docs/adr/0086, section 7.4), so a
/// default of another bound, or a literal, is read as the text it is and held
/// to the bound of the place the answer is written to there. A text an
/// algorithm is lent as a view answers one that owns its bytes as well: the
/// default may be a text that ends where it is computed.
template <typename T> struct Answered {
    using type = T;
};

template <std::size_t Max, std::size_t Min> struct Answered<Bounded<std::string, Max, Min>> {
    using type = std::string;
};

template <std::size_t N, std::size_t Max, std::size_t Min> struct Answered<Bounded<InlineText<N>, Max, Min>> {
    using type = std::string;
};

template <> struct Answered<std::string_view> {
    using type = std::string;
};

template <std::size_t Max, std::size_t Min> struct Answered<Bounded<std::vector<std::uint8_t>, Max, Min>> {
    using type = std::vector<std::uint8_t>;
};

}  // namespace Detail

/// `value ?? fallback` (docs/adr/0055): the value `value` holds when it is
/// present, and what `fallback` answers when it is absent. `value` is read once,
/// and `fallback` is called only when `value` is absent, so a failure it would
/// record (an overflow of a checked operation it computes) is recorded only
/// then. A fallback of `T` answers a `T`; a fallback that may itself be absent
/// answers an optional value, absent when both are. A bounded text or byte
/// string answers the plain one it holds ([`Detail::Answered`]).
template <typename T, typename F> auto otherwise(const std::optional<T> &value, F &&fallback) {
    using Fallback = std::decay_t<std::invoke_result_t<F>>;
    using Value = typename Detail::Answered<T>::type;
    if constexpr (Detail::IsOptional<Fallback>::value || std::is_same_v<Fallback, std::nullopt_t>) {
        if (value.has_value()) {
            return std::optional<Value>(Value(*value));
        }
        return std::optional<Value>(std::forward<F>(fallback)());
    } else {
        if (value.has_value()) {
            return Value(*value);
        }
        return static_cast<Value>(std::forward<F>(fallback)());
    }
}

/// What `map` makes of the value `value` holds, as an optional value: absent
/// where `value` is absent, and `map` is not called then, so a failure it would
/// record (a text past the bound of the place it is written to) is recorded only
/// for a present value.
template <typename T, typename F>
auto mapPresent(const std::optional<T> &value, F &&map)
    -> std::optional<std::decay_t<std::invoke_result_t<F, const T &>>> {
    if (!value.has_value()) {
        return std::nullopt;
    }
    return std::forward<F>(map)(*value);
}

/// A present value of an optional as a `<log>` shows it: a `bool` as `true` or
/// `false`, a number as the shortest text that reads back as it, and a text,
/// or the name an enum's `sceLogName` gives its value, as itself. An absent
/// value is shown as `null` by the caller, which knows it is absent.
template <typename V> std::string presentText(const V &value) {
    if constexpr (std::is_same_v<V, bool>) {
        return value ? "true" : "false";
    } else if constexpr (std::is_arithmetic_v<V>) {
        char text[64];
        const auto written = std::to_chars(text, text + sizeof(text), value);
        return std::string(text, written.ptr);
    } else {
        return std::string(value);
    }
}

}  // namespace SCE::Forge

#endif  // SCE_CPP_SCE_FORGE_OPTIONAL_H
