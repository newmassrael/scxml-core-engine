// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#ifndef SCE_CPP_COMMON_PARAM_VALUE_H
#define SCE_CPP_COMMON_PARAM_VALUE_H

#include "SCXMLTypes.h"
#include "common/Latin1Bytes.h"

#include <cstdint>
#include <memory>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>

/*
 * The writers of a composed value a `<send>` carries, by its type, each a function object of
 * the value that answers the `ScriptValue` a send holds a param in (docs/adr/0086, section
 * 5.2): a machine hands the one of a part to the one of the value that holds it, so a list of a
 * list is written by one object made of another. A record and a union are written by a function
 * the machine declares beside its types.
 */
namespace SCE::Common {

/**
 * The writer of a number, a truth value, a text, a byte string or an enum, as a scalar param is
 * written: an integer of at most 32 bits widened to `int64_t` and a real to `double`, both
 * exactly; a 64-bit integer as the text of its digits; an enum as the name its document
 * declares, which the `sceLogName` declared beside its type answers; and a byte string as its
 * Latin-1 text
 */
inline auto paramValue() {
    return [](const auto &value) -> ::ScriptValue {
        using T = std::decay_t<decltype(value)>;
        if constexpr (std::is_enum_v<T>) {
            return ::ScriptValue(std::in_place_type<std::string>, std::string(sceLogName(value)));
        } else if constexpr (std::is_same_v<T, bool>) {
            return ::ScriptValue(std::in_place_type<bool>, value);
        } else if constexpr (std::is_integral_v<T> && sizeof(T) == sizeof(uint64_t)) {
            return ::ScriptValue(std::in_place_type<std::string>, std::to_string(value));
        } else if constexpr (std::is_integral_v<T>) {
            return ::ScriptValue(std::in_place_type<int64_t>, static_cast<int64_t>(value));
        } else if constexpr (std::is_floating_point_v<T>) {
            return ::ScriptValue(std::in_place_type<double>, static_cast<double>(value));
        } else if constexpr (std::is_convertible_v<const T &, std::string_view>) {
            const std::string_view text = value;
            return ::ScriptValue(std::in_place_type<std::string>, text);
        } else {
            return ::ScriptValue(std::in_place_type<std::string>, ::SCE::Latin1Bytes::textOf(value));
        }
    };
}

/** The writer of a value that may be absent, as `null` where it is, a present one written by `write`. */
template <typename Write> auto paramOptional(Write write) {
    return [write](const auto &value) -> ::ScriptValue {
        return value.has_value() ? write(*value) : ::ScriptValue(::ScriptNull{});
    };
}

/** The writer of a list, each element written by `write` in the list's order. */
template <typename Write> auto paramList(Write write) {
    return [write](const auto &value) -> ::ScriptValue {
        auto items = std::make_shared<::ScriptArray>();
        items->elements.reserve(value.size());
        for (const auto &element : value) {
            items->elements.push_back(write(element));
        }
        return ::ScriptValue(std::in_place_type<std::shared_ptr<::ScriptArray>>, std::move(items));
    };
}

}  // namespace SCE::Common

#endif  // SCE_CPP_COMMON_PARAM_VALUE_H
