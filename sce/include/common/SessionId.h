// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE::SessionId — the id of a root session, the value of the system variable
// `_sessionid` (docs/adr/0045, "Questions the owner answered" 2). A session has its id
// whether or not it is ever saved, so the id is no part of the saved-state runtime, and a
// machine that never saves includes nothing of it (docs/adr/0236, D3).
//
// `_sessionid` is bound when a session is loaded and kept until it ends, and it is an XML
// Nmtoken: another session addresses this one as `#_scxml_<id>`, and every child's id is
// its parent's and the id the child was started under, `<parent>.<invokeid>`. So a root's
// id is never empty. The host may give it when it creates the machine (refusalOf tells it
// when what it gives is not an Nmtoken, rather than having it replaced), and where it
// gives none the runtime draws one (draw), a UUID version 4 in lowercase hexadecimal with
// hyphens, the one spelling every backend draws. A restore binds the saved id instead of
// either, since the session carries on.
//
// A root draws its incarnation with its id, from the same source (drawIncarnation,
// docs/adr/0150, D6): 16 bytes that tell a session made again under the id an earlier one
// had from it. A restore keeps it, every session of a tree holds its root's, and a saved
// state writes it once, at its root, as incarnationText spells it.
//
// The Go, Python, Kotlin and Rust runtimes each have a session id module of their own,
// which draws and refuses as this one does.

#ifndef SCE_CPP_COMMON_SESSION_ID_H
#define SCE_CPP_COMMON_SESSION_ID_H

#include <array>
#include <cstdint>
#include <optional>
#include <random>
#include <string>
#include <string_view>

namespace SCE::SessionId {

namespace detail {

/// The digits of a number written in lowercase hexadecimal, each at its value.
inline constexpr std::string_view LOWER_HEX_DIGITS = "0123456789abcdef";

/// The digits of a number written in uppercase hexadecimal, each at its value.
inline constexpr std::string_view UPPER_HEX_DIGITS = "0123456789ABCDEF";

/// The byte `c` is, as a number. Every comparison of a range and every sum takes this, so
/// no character is read as a number where it stands.
inline constexpr std::uint32_t byteValue(char c) {
    return static_cast<std::uint32_t>(std::char_traits<char>::to_int_type(c));
}

/// XML 1.0 `NameStartChar`.
inline bool isNameStartChar(std::uint32_t c) {
    return (c == 0x3AU) || ((c >= 0x41U) && (c <= 0x5AU)) || (c == 0x5FU) || ((c >= 0x61U) && (c <= 0x7AU)) ||
           ((c >= 0xC0U) && (c <= 0xD6U)) || ((c >= 0xD8U) && (c <= 0xF6U)) || ((c >= 0xF8U) && (c <= 0x2FFU)) ||
           ((c >= 0x370U) && (c <= 0x37DU)) || ((c >= 0x37FU) && (c <= 0x1FFFU)) ||
           ((c >= 0x200CU) && (c <= 0x200DU)) || ((c >= 0x2070U) && (c <= 0x218FU)) ||
           ((c >= 0x2C00U) && (c <= 0x2FEFU)) || ((c >= 0x3001U) && (c <= 0xD7FFU)) ||
           ((c >= 0xF900U) && (c <= 0xFDCFU)) || ((c >= 0xFDF0U) && (c <= 0xFFFDU)) ||
           ((c >= 0x10000U) && (c <= 0xEFFFFU));
}

/// XML 1.0 `NameChar`.
inline bool isNameChar(std::uint32_t c) {
    return isNameStartChar(c) || (c == 0x2DU) || (c == 0x2EU) || ((c >= 0x30U) && (c <= 0x39U)) || (c == 0xB7U) ||
           ((c >= 0x300U) && (c <= 0x36FU)) || ((c >= 0x203FU) && (c <= 0x2040U));
}

/// The code point of the UTF-8 sequence at `text[at]`, advancing `at` past it; U+FFFD for
/// a byte that starts no well-formed sequence, one byte consumed, as the other backends
/// read a malformed text.
inline std::uint32_t nextCodePoint(std::string_view text, std::size_t &at) {
    const std::uint32_t lead = byteValue(text[at]);
    std::size_t length = 0U;
    std::uint32_t point = 0U;
    if (lead < 0x80U) {
        ++at;
        return lead;
    }
    if ((lead >= 0xC2U) && (lead <= 0xDFU)) {
        length = 2U;
        point = lead & 0x1FU;
    } else if ((lead >= 0xE0U) && (lead <= 0xEFU)) {
        length = 3U;
        point = lead & 0x0FU;
    } else if ((lead >= 0xF0U) && (lead <= 0xF4U)) {
        length = 4U;
        point = lead & 0x07U;
    } else {
        ++at;
        return 0xFFFDU;
    }
    if ((at + length) > text.size()) {
        ++at;
        return 0xFFFDU;
    }
    for (std::size_t i = 1U; i < length; ++i) {
        const std::uint32_t continuation = byteValue(text[at + i]);
        if ((continuation & 0xC0U) != 0x80U) {
            ++at;
            return 0xFFFDU;
        }
        point = (point << 6U) | (continuation & 0x3FU);
    }
    const bool overlong = ((length == 3U) && (point < 0x800U)) || ((length == 4U) && (point < 0x10000U));
    if (overlong || (point > 0x10FFFFU) || ((point >= 0xD800U) && (point <= 0xDFFFU))) {
        ++at;
        return 0xFFFDU;
    }
    at += length;
    return point;
}

/// `point` as `U+` writes it after the sign: uppercase hexadecimal, four digits at least.
inline std::string codePointDigits(std::uint32_t point) {
    std::uint32_t count = 4U;
    while ((point >> (4U * count)) != 0U) {
        ++count;
    }
    std::string out;
    for (std::uint32_t at = count; at > 0U; --at) {
        out += UPPER_HEX_DIGITS[(point >> (4U * (at - 1U))) & 0x0FU];
    }
    return out;
}

}  // namespace detail

/// Why `sessionId` is not an id a session may have, or nullopt when it is one: an XML 1.0
/// Nmtoken, one name character or more (production `Nmtoken`, fifth edition).
inline std::optional<std::string> refusalOf(std::string_view sessionId) {
    if (sessionId.empty()) {
        return "the session id is empty, and a session id is one name character or more (an XML Nmtoken)";
    }
    std::size_t at = 0U;
    while (at < sessionId.size()) {
        const std::size_t before = at;
        const std::uint32_t point = detail::nextCodePoint(sessionId, at);
        // A byte that starts no well-formed sequence reads as U+FFFD, one byte wide, and is no
        // name character however the replacement character itself is classed.
        const bool malformed = (point == 0xFFFDU) && ((at - before) == 1U);
        if (malformed || !detail::isNameChar(point)) {
            return std::string("the session id holds U+") + detail::codePointDigits(point) +
                   ", which is not a name character: a session id is an XML Nmtoken (letters, digits, '.', '-', '_', "
                   "':')";
        }
    }
    return std::nullopt;
}

/// Whether `sessionId` is an XML 1.0 Nmtoken.
inline bool isNmtoken(std::string_view sessionId) {
    return !refusalOf(sessionId).has_value();
}

/// The incarnation of a root session (docs/adr/0150, D6): 16 bytes drawn with its id.
using Incarnation = std::array<std::uint8_t, 16>;

namespace detail {

/// 16 bytes of the platform's randomness, the one source an id and an incarnation are
/// drawn from.
inline std::array<std::uint8_t, 16> drawnBytes() {
    thread_local std::mt19937_64 generator = []() {
        std::random_device device;
        std::seed_seq seed{device(), device(), device(), device(), device(), device(), device(), device()};
        return std::mt19937_64(seed);
    }();
    std::array<std::uint8_t, 16> bytes{};
    for (std::size_t half = 0U; half < 2U; ++half) {
        const std::uint64_t word = generator();
        for (std::size_t i = 0U; i < 8U; ++i) {
            bytes[(half * 8U) + i] = static_cast<std::uint8_t>(word >> (8U * i));
        }
    }
    return bytes;
}

/// The two lowercase hexadecimal digits of `byte`, appended to `out`.
inline void appendHexByte(std::string &out, std::uint8_t byte) {
    const std::uint32_t value = static_cast<std::uint32_t>(byte);
    out += LOWER_HEX_DIGITS[value >> 4U];
    out += LOWER_HEX_DIGITS[value & 0x0FU];
}

/// The value of the lowercase hexadecimal digit `digit`, or nullopt for any other character.
inline std::optional<std::uint32_t> lowerHexValue(char digit) {
    const std::size_t value = LOWER_HEX_DIGITS.find(digit);
    if (value == std::string_view::npos) {
        return std::nullopt;
    }
    return static_cast<std::uint32_t>(value);
}

}  // namespace detail

/// A session id drawn from the platform's randomness, a UUID version 4 (RFC 9562, section
/// 5.4) in lowercase hexadecimal in groups of 8, 4, 4, 4 and 12, for a session whose host
/// gave none.
inline std::string draw() {
    std::array<std::uint8_t, 16> bytes = detail::drawnBytes();
    bytes[6] = static_cast<std::uint8_t>((static_cast<std::uint32_t>(bytes[6]) & 0x0FU) | 0x40U);
    bytes[8] = static_cast<std::uint8_t>((static_cast<std::uint32_t>(bytes[8]) & 0x3FU) | 0x80U);
    std::string out;
    out.reserve(36U);
    for (std::size_t i = 0U; i < bytes.size(); ++i) {
        if ((i == 4U) || (i == 6U) || (i == 8U) || (i == 10U)) {
            out += '-';
        }
        detail::appendHexByte(out, bytes[i]);
    }
    return out;
}

/// An incarnation drawn from the source `draw` draws an id from, for a root a host creates
/// (docs/adr/0150, D6).
inline Incarnation drawIncarnation() {
    return detail::drawnBytes();
}

/// `incarnation` as a saved state writes it: its 16 bytes in 32 lowercase hexadecimal digits.
inline std::string incarnationText(const Incarnation &incarnation) {
    std::string out;
    out.reserve(incarnation.size() * 2U);
    for (const std::uint8_t byte : incarnation) {
        detail::appendHexByte(out, byte);
    }
    return out;
}

/// The incarnation `text` spells in 32 lowercase hexadecimal digits, or nullopt for any other
/// text.
inline std::optional<Incarnation> incarnationOfText(std::string_view text) {
    Incarnation incarnation{};
    if (text.size() != (incarnation.size() * 2U)) {
        return std::nullopt;
    }
    for (std::size_t at = 0U; at < incarnation.size(); ++at) {
        const std::optional<std::uint32_t> high = detail::lowerHexValue(text[2U * at]);
        const std::optional<std::uint32_t> low = detail::lowerHexValue(text[(2U * at) + 1U]);
        if (!high.has_value() || !low.has_value()) {
            return std::nullopt;
        }
        incarnation[at] = static_cast<std::uint8_t>((*high << 4U) | *low);
    }
    return incarnation;
}

}  // namespace SCE::SessionId

#endif  // SCE_CPP_COMMON_SESSION_ID_H
