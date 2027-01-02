// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE::JsonText — how SCE writes a string into JSON text.
//
// One form for every engine (ARCHITECTURE.md, "JSON Text (Single Source of
// Truth)"): `"` and `\` escaped, the five short forms \b \f \n \r \t, every
// other U+0000-U+001F as \u00xx in lowercase hex, and every other byte as it
// is. It is the form nlohmann's writer produces, so a string written here and
// one written through nlohmann are the same bytes. tests/json_text/
// string_escape.json holds the cases every engine is measured against.
//
// A float is written one way too (ARCHITECTURE.md, "JSON Number Text (Single
// Source of Truth)"): as ECMAScript's Number::toString spells it. tests/
// json_text/real_text.json holds those cases.
//
// And how deep a JSON text any runtime reads may nest (MAX_DEPTH), with the scan of
// a text's brackets (nestsTooDeep) that says so before a reader descends. A value a
// script built leaves its engine no deeper (valueNestsTooDeep).
//
// Header-only and dependency-free because its callers include header-only
// helpers that generated code compiles without nlohmann.

#ifndef SCE_CPP_COMMON_JSON_TEXT_H
#define SCE_CPP_COMMON_JSON_TEXT_H

#include <array>
#include <charconv>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <string_view>

namespace SCE::JsonText {

/// The most containers a JSON text nests that any runtime reads: an object or an array
/// that would stand in this many others is refused as it opens. RFC 8259 (section 9) lets
/// a reader set the limit.
///
/// One number on every runtime, since a state one saves another reads and a delivery one
/// refuses every other refuses: `sce_rust_runtime::json::MAX_DEPTH`, which says why it is
/// this one. The shared cases at the bound and one past it
/// (tests/json_text/payload_refusal.json) hold this runtime to it.
inline constexpr std::uint32_t MAX_DEPTH = 64;

/// Whether @p text opens a container past MAX_DEPTH, decided over its brackets alone: a text
/// is skipped from its opening quote to the next quote no backslash escapes, each `{` and
/// `[` outside one opens a level and each `}` and `]` closes one. The walk takes no call
/// and holds one number, so it is what a reader that descends by recursion is asked before
/// the text is handed to it (docs/adr/0087, "Amendment (2026-12-25)").
[[nodiscard]] inline bool nestsTooDeep(std::string_view text) {
    std::uint32_t open = 0U;
    std::size_t at = 0U;
    while (at < text.size()) {
        const char c = text[at];
        ++at;
        if (c == '"') {
            while ((at < text.size()) && (text[at] != '"')) {
                at += (text[at] == '\\') ? std::size_t{2U} : std::size_t{1U};
            }
            ++at;  // past the closing quote
        } else if ((c == '{') || (c == '[')) {
            if (open >= MAX_DEPTH) {
                return true;
            }
            ++open;
        } else {
            if (((c == '}') || (c == ']')) && (open > 0U)) {
                --open;
            }
        }
    }
    return false;
}

/// What is said of a value a script built that is not copied out of its engine: one that nests
/// past MAX_DEPTH, or that holds itself, which nests past any depth. A value leaves to become a
/// text or another session's data, and no runtime reads either back past the bound
/// (docs/adr/0246, D2).
inline std::string valueNestsTooDeep() {
    return "the value nests deeper than the " + std::to_string(MAX_DEPTH) +
           " levels a value leaves its script engine at, or holds itself";
}

namespace detail {

/// The digits of a number written in decimal, each at its value.
inline constexpr std::string_view DECIMAL_DIGITS = "0123456789";

/// The digits of a number written in lowercase hexadecimal, each at its value.
inline constexpr std::string_view HEX_DIGITS = "0123456789abcdef";

/// The byte `c` is, as a number. Every comparison of a range and every sum takes this, so
/// no character is read as a number where it stands.
inline constexpr std::uint32_t byteValue(char c) {
    return static_cast<std::uint32_t>(std::char_traits<char>::to_int_type(c));
}

inline constexpr bool isDigit(char c) {
    return (byteValue(c) >= byteValue('0')) && (byteValue(c) <= byteValue('9'));
}

/// The exponent written after the `e` of a scientific text: a sign and its digits.
inline std::int32_t exponentValue(std::string_view written) {
    std::int32_t magnitude = 0;
    for (const char c : written) {
        if (isDigit(c)) {
            magnitude = (magnitude * 10) + static_cast<std::int32_t>(byteValue(c) - byteValue('0'));
        }
    }
    return (!written.empty() && (written.front() == '-')) ? -magnitude : magnitude;
}

/// Whether two doubles, neither of them a NaN, are one value.
inline bool sameValue(double left, double right) {
    return !(left < right) && !(left > right);
}

/// The scientific text in `buffer[0, length)` (`d[.ddd]e[+-]XX`) moved one unit in its
/// last place, up when `up` and down otherwise, and written back over `buffer` in the
/// same form: its length, or 0 when it does not fit. Going up from `9.99e+04` gives
/// `1.00e+05`; going down from `1.00e+05` gives `9.99e+04`, because below a power of ten
/// the places are ten times finer.
inline std::size_t stepScientific(char *buffer, std::size_t size, std::size_t length, bool up) {
    const std::string_view text(buffer, length);
    const std::size_t marker = text.find('e');
    // The decimal point is the locale's, and the text it is read back from is `printf`'s.
    const char point = (marker > 1U) ? text[1] : '.';
    std::string digits;
    const std::string_view mantissa = text.substr(0U, marker);
    for (const char c : mantissa) {
        if (isDigit(c)) {
            digits += c;
        }
    }
    std::int32_t exponent = exponentValue(text.substr(marker + 1U));
    if (up) {
        std::size_t place = digits.size();
        while ((place > 0U) && (digits[place - 1U] == '9')) {
            --place;
            digits[place] = '0';
        }
        if (place == 0U) {
            digits[0] = '1';
            ++exponent;
        } else {
            digits[place - 1U] = DECIMAL_DIGITS[(byteValue(digits[place - 1U]) - byteValue('0')) + 1U];
        }
    } else if ((digits.find_first_not_of('0', 1U) == std::string::npos) && (digits[0] == '1')) {
        static_cast<void>(digits.assign(digits.size(), '9'));  // assign returns digits itself
        --exponent;
    } else {
        std::size_t place = digits.size();
        while (digits[place - 1U] == '0') {
            --place;
            digits[place] = '9';
        }
        digits[place - 1U] = DECIMAL_DIGITS[(byteValue(digits[place - 1U]) - byteValue('0')) - 1U];
    }
    std::string out(1U, digits[0]);
    if (digits.size() > 1U) {
        out += point;
        static_cast<void>(out.append(digits, 1U, std::string::npos));  // append returns out itself
    }
    // A sign and two digits at least, as `printf` writes an exponent.
    const std::int32_t magnitude = std::abs(exponent);
    out += 'e';
    out += (exponent < 0) ? '-' : '+';
    if (magnitude < 10) {
        out += '0';
    }
    out += std::to_string(magnitude);
    if (out.size() >= size) {
        return 0U;
    }
    // The terminator too, since the text is read back from `buffer` as a C string. The copy
    // returns `buffer`.
    static_cast<void>(std::char_traits<char>::copy(buffer, out.c_str(), out.size() + 1U));
    return out.size();
}

/// The shortest scientific digits of a positive finite double, written into
/// `buffer` as `d[.ddd]e[+-]XX` (the exponent signed, two digits at least), and
/// their length: the form `std::to_chars(..., std::chars_format::scientific)`
/// gives.
///
/// Through `printf`, which every library has. libstdc++ declares no
/// floating-point `to_chars` before GCC 11, so a platform whose compiler is older
/// (the product's own build was GCC 9.5: `'std::chars_format' has not been
/// declared`, measured 2026-10-06) could not compile this header at all, and the
/// compiler is the platform's to choose and not ours. The smallest precision at which
/// some digit string reads back as the same double is the shortest digits, and of the
/// strings at that precision the one nearest the value is the one `to_chars` returns.
/// `printf` rounds to nearest, but the nearest string need not be the one that reads
/// back: just below a power of two the doubles are twice as close on the lower side, so
/// the interval that reads back as the value is lopsided and the nearest string can lie
/// outside it while the next one on the other side lies inside (2^-44 is
/// 5.6843418860808014869e-14; `...801e-14` reads back as its lower neighbour and
/// `...802e-14` as itself). The string on the other side of the value is therefore tried
/// before the precision is widened. `tests/common/JsonTextTest.cpp` holds the fallback to
/// the table, and to `to_chars` on a compiler that has both.
inline std::size_t scientificByPrintf(char *buffer, std::size_t size, double value) {
    for (std::int32_t precision = 0; precision <= 17; ++precision) {
        const std::int32_t written = std::snprintf(buffer, size, "%.*e", precision, value);
        if (written <= 0) {
            continue;
        }
        const double nearest = std::strtod(buffer, nullptr);
        if (sameValue(nearest, value)) {
            return static_cast<std::size_t>(written);
        }
        const bool below = (nearest < value);
        const std::size_t across = stepScientific(buffer, size, static_cast<std::size_t>(written), below);
        if ((across != 0U) && sameValue(std::strtod(buffer, nullptr), value)) {
            return across;
        }
    }
    return 0U;  // not reached: 17 significant digits read back every double
}

#if defined(__cpp_lib_to_chars) && (__cpp_lib_to_chars >= 201611L)
#define SCE_JSON_TEXT_HAS_FLOAT_TO_CHARS 1

inline std::size_t scientificByToChars(char *buffer, std::size_t size, double value) {
    const auto written = std::to_chars(buffer, buffer + size, value, std::chars_format::scientific);
    return static_cast<std::size_t>(written.ptr - buffer);
}

inline std::size_t scientific(char *buffer, std::size_t size, double value) {
    return scientificByToChars(buffer, size, value);
}
#else
inline std::size_t scientific(char *buffer, std::size_t size, double value) {
    return scientificByPrintf(buffer, size, value);
}
#endif

/// `numberText` over a chosen way of getting the shortest scientific digits.
template <typename Scientific> inline std::string numberTextWith(double value, Scientific shortestDigits) {
    if (std::isnan(value)) {
        return "NaN";
    }
    if (std::isinf(value)) {
        return (value > 0.0) ? "Infinity" : "-Infinity";
    }
    if (std::fpclassify(value) == FP_ZERO) {
        return "0";
    }
    std::array<char, 40> buffer{};
    const std::size_t length = shortestDigits(buffer.data(), buffer.size(), std::fabs(value));
    const std::string_view text(buffer.data(), length);
    const std::size_t marker = text.find('e');
    std::string digits;
    const std::string_view mantissa = text.substr(0U, marker);
    for (const char c : mantissa) {
        // Digits only: the decimal point a locale writes is not one of them.
        if (isDigit(c)) {
            digits += c;
        }
    }
    // The exponent is a sign and at least two digits.
    const std::int32_t exponent = exponentValue(text.substr(marker + 1U));
    // The value is `0.<digits> * 10^point`; the specification's `k` and `n`.
    const std::int32_t k = static_cast<std::int32_t>(digits.size());
    const std::int32_t point = exponent + 1;
    std::string out = (value < 0.0) ? "-" : "";
    // Each `append` returns `out` itself, which is cast away.
    if ((k <= point) && (point <= 21)) {
        out += digits;
        static_cast<void>(out.append(static_cast<std::size_t>(point - k), '0'));
    } else if ((0 < point) && (point <= 21)) {
        static_cast<void>(out.append(digits, 0U, static_cast<std::size_t>(point)));
        out += '.';
        static_cast<void>(out.append(digits, static_cast<std::size_t>(point), std::string::npos));
    } else if ((-6 < point) && (point <= 0)) {
        out += "0.";
        static_cast<void>(out.append(static_cast<std::size_t>(-point), '0'));
        out += digits;
    } else {
        const std::int32_t power = point - 1;
        out += digits[0];
        if (k > 1) {
            out += '.';
            static_cast<void>(out.append(digits, 1U, std::string::npos));
        }
        out += 'e';
        out += (power < 0) ? '-' : '+';
        out += std::to_string(std::abs(power));
    }
    return out;
}

}  // namespace detail

/// A 64-bit float as ECMAScript's `Number::toString` spells it, radix 10: the
/// fewest digits that read back as the same double, in decimal notation when
/// `1e-6 <= |x| < 1e21` and as `d[.ddd]e[+-]n` otherwise, no fraction on a whole
/// value and `0` for either zero. A value that is not finite is spelled `NaN`,
/// `Infinity` or `-Infinity`, as `String(x)` does; a JSON writer, which has no
/// spelling for those, tests `std::isfinite` before it calls this.
///
/// The shortest digits (and the nearest of them) are what `printf`'s `%g` family
/// cannot give: `%.17g` writes 0.1 as `0.10000000000000001` and the default
/// stream precision writes pi as `3.14159`. `std::to_chars` in scientific form
/// gives them where the library has it, and `printf` at the smallest precision
/// that reads back gives the same ones where it does not (`detail::scientific`).
/// The layout is the specification's.
inline std::string numberText(double value) {
    return detail::numberTextWith(value, detail::scientific);
}

/// Append `text` to `out` as the body of a JSON string: escaped, unquoted.
inline void appendEscaped(std::string &out, std::string_view text) {
    for (const char c : text) {
        // The byte and not the `char`, which is signed on the common ABIs: a signed
        // comparison reads every UTF-8 byte above 0x7F as a control character.
        const std::uint32_t byte = detail::byteValue(c);
        if (c == '"') {
            out += "\\\"";
        } else if (c == '\\') {
            out += "\\\\";
        } else if (c == '\b') {
            out += "\\b";
        } else if (c == '\f') {
            out += "\\f";
        } else if (c == '\n') {
            out += "\\n";
        } else if (c == '\r') {
            out += "\\r";
        } else if (c == '\t') {
            out += "\\t";
        } else if (byte < 0x20U) {
            out += "\\u00";
            out += detail::HEX_DIGITS[byte >> 4U];
            out += detail::HEX_DIGITS[byte & 0x0FU];
        } else {
            out += c;
        }
    }
}

/// `text` as the body of a JSON string: escaped, unquoted.
inline std::string escaped(std::string_view text) {
    std::string out;
    out.reserve(text.size());
    appendEscaped(out, text);
    return out;
}

/// `text` as a JSON string: escaped and quoted.
inline std::string quoted(std::string_view text) {
    std::string out;
    out.reserve(text.size() + 2U);
    out += '"';
    appendEscaped(out, text);
    out += '"';
    return out;
}

}  // namespace SCE::JsonText

#endif  // SCE_CPP_COMMON_JSON_TEXT_H
