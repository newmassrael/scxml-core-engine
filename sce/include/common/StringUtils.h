// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#ifndef SCE_CPP_COMMON_STRING_UTILS_H
#define SCE_CPP_COMMON_STRING_UTILS_H

#include <cstdint>
#include <string>

namespace SCE {

/// The number a character of a text is, from 0 to 255 whether or not `char` is signed.
[[nodiscard]] constexpr std::uint32_t codeUnitOf(char c) noexcept {
    return static_cast<std::uint32_t>(std::char_traits<char>::to_int_type(c));
}

/// Whether `c` is one of the ten ASCII digits.
[[nodiscard]] constexpr bool isAsciiDigit(char c) noexcept {
    return (codeUnitOf(c) >= codeUnitOf('0')) && (codeUnitOf(c) <= codeUnitOf('9'));
}

/// Whether `c` is an ASCII capital letter.
[[nodiscard]] constexpr bool isAsciiUpper(char c) noexcept {
    return (codeUnitOf(c) >= codeUnitOf('A')) && (codeUnitOf(c) <= codeUnitOf('Z'));
}

/// Whether `c` is an ASCII letter, RFC 5234's ALPHA; the C locale has no say.
[[nodiscard]] constexpr bool isAsciiLetter(char c) noexcept {
    return isAsciiUpper(c) || ((codeUnitOf(c) >= codeUnitOf('a')) && (codeUnitOf(c) <= codeUnitOf('z')));
}

/// `c`, made small when it is an ASCII capital letter.
[[nodiscard]] constexpr char lowerAscii(char c) noexcept {
    if (!isAsciiUpper(c)) {
        return c;
    }
    const std::uint32_t small = (codeUnitOf(c) - codeUnitOf('A')) + codeUnitOf('a');
    return std::char_traits<char>::to_char_type(static_cast<std::char_traits<char>::int_type>(small));
}

/**
 * @brief Whether an event name is one the platform generates
 *
 * @param eventName Event name to check
 * @return true if event name starts with "done." or "error."
 */
inline bool isPlatformEvent(const std::string &eventName) {
    // §scxml-3.12.3: the events the implementation generates on its own all live under
    // these two prefixes — done.state.id / done.invoke.id, and the error.* family
    // (error.execution, error.communication, error.platform).
    // `compare` from position 0 answers a name shorter than the prefix as unequal.
    return (eventName.compare(0U, 5U, "done.") == 0) || (eventName.compare(0U, 6U, "error.") == 0);
}

/**
 * @brief Make every ASCII capital letter of a text small, in place, and keep every other byte.
 *
 * The texts this is for are ASCII by their grammars: a URI scheme (RFC 3986 section 3.1 compares
 * it case-insensitively), a type URI, a log level's name. `std::tolower` is the wrong tool for
 * them twice over: it answers by the C locale, and a `char` past 0x7F is negative, which it
 * takes as undefined behaviour; and its `int` answer narrowed back into the `char` is the
 * conversion MSVC reports as data loss (C4244).
 */
inline void lowerAsciiInPlace(std::string &text) {
    for (char &c : text) {
        c = lowerAscii(c);
    }
}

}  // namespace SCE

#endif  // SCE_CPP_COMMON_STRING_UTILS_H
