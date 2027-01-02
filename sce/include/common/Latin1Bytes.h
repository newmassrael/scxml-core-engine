// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE::Latin1Bytes — how a byte string rides in a text.
//
// JSON has no byte string, so a `bytes` value crosses a wire, a `<param>` and a saved
// state as its byte-exact Latin-1 text: each byte is the character of that code
// point, so every one of the 256 values is one character and back (docs/adr/0005,
// decision 2; docs/SCE_ACCEPTED_SUBSET.md, "`bytes` on the wire"). The text itself is
// UTF-8 like every text here, which makes a byte above 0x7F the two bytes of its
// character: 0xFF is `C3 BF`. Printable ASCII, which is what a bytes guard compares,
// is the same bytes either way.
//
// Header-only and dependency-free because its callers are header-only helpers that a
// generated machine compiles against `sce/include` alone, with no runtime library.

#ifndef SCE_CPP_COMMON_LATIN1_BYTES_H
#define SCE_CPP_COMMON_LATIN1_BYTES_H

#include "common/StringUtils.h"

#include <cstddef>
#include <cstdint>
#include <initializer_list>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace SCE::Latin1Bytes {

/// The text `bytes` spells: each byte the UTF-8 of the character of its code point. `Bytes` is
/// any list of bytes: one that grows, one held in place and a view of either alike.
template <typename Bytes> std::string textOf(const Bytes &bytes) {
    std::string text;
    text.reserve(bytes.size());
    const auto append = [&text](std::uint32_t unit) {
        text += std::char_traits<char>::to_char_type(static_cast<std::char_traits<char>::int_type>(unit));
    };
    for (const uint8_t byte : bytes) {
        const auto code = static_cast<std::uint32_t>(byte);
        if (code < 0x80U) {
            append(code);
        } else {
            append(0xC0U | (code >> 6U));
            append(0x80U | (code & 0x3FU));
        }
    }
    return text;
}

/// The text the bytes written in braces spell.
inline std::string textOf(std::initializer_list<uint8_t> bytes) {
    return textOf<std::initializer_list<uint8_t>>(bytes);
}

/// The bytes `text` spells, written to `out`, which is replaced. An empty string when
/// `text` is a byte string, else why it is not — a clause the caller names the field
/// before, as `'frame' carries a character above U+00FF, which no single byte spells`.
/// A character past U+00FF is no byte and is refused, never cut or wrapped.
inline std::string bytesOf(std::string_view text, std::vector<uint8_t> &out) {
    std::vector<uint8_t> bytes;
    bytes.reserve(text.size());
    std::size_t i = 0;
    while (i < text.size()) {
        const std::uint32_t lead = ::SCE::codeUnitOf(text[i]);
        if (lead < 0x80U) {
            bytes.push_back(static_cast<uint8_t>(lead));
            i += 1U;
        } else if (((lead == 0xC2U) || (lead == 0xC3U)) && ((i + 1U) < text.size()) &&
                   ((::SCE::codeUnitOf(text[i + 1U]) & 0xC0U) == 0x80U)) {
            bytes.push_back(static_cast<uint8_t>(((lead & 0x03U) << 6U) | (::SCE::codeUnitOf(text[i + 1U]) & 0x3FU)));
            i += 2U;
        } else if ((lead >= 0xC4U) && (lead <= 0xF4U)) {
            // The lead of a character past U+00FF, which no single byte spells.
            return "carries a character above U+00FF, which no single byte spells";
        } else {
            return "is not valid UTF-8 text";
        }
    }
    // The caller's old list goes with `bytes` as this returns.
    out.swap(bytes);
    return {};
}

}  // namespace SCE::Latin1Bytes

#endif  // SCE_CPP_COMMON_LATIN1_BYTES_H
