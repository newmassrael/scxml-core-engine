// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// sce_forge_runtime — utf8
// Whether bytes are well-formed UTF-8 (RFC 3629): what a codec's text holds,
// which a decode refuses otherwise, and what a text held to its bound
// (`Text<MAX>`, sce/forge/bounded.h) is made of. And the bytes one Unicode
// scalar value is encoded in, which an algorithm appends to a text it builds.

#ifndef SCE_CPP_SCE_FORGE_UTF8_H
#define SCE_CPP_SCE_FORGE_UTF8_H

#include <array>
#include <cstddef>
#include <cstdint>
#include <string_view>

namespace SCE::Forge {

namespace Detail {

/// A byte as a number. A `char` is read as the unsigned byte it holds, never
/// as the number a signed `char` would give.
[[nodiscard]] constexpr std::uint32_t utf8_byte(char byte) noexcept {
    return static_cast<std::uint32_t>(std::char_traits<char>::to_int_type(byte));
}

/// The same for the byte of a byte string, of any other one-byte type.
template <typename Byte> [[nodiscard]] constexpr std::uint32_t utf8_byte(Byte byte) noexcept {
    return static_cast<std::uint32_t>(static_cast<std::uint8_t>(byte));
}

}  // namespace Detail

/// Whether the `n` bytes at `p` are well-formed UTF-8, each read as the byte
/// it holds: the bytes of a byte string (`std::uint8_t`) or of a text
/// (`char`) alike, so a text is checked as it is held, with no cast of its
/// pointer.
template <typename Byte> [[nodiscard]] constexpr bool is_well_formed_utf8(const Byte *p, std::size_t n) noexcept {
    static_assert(sizeof(Byte) == 1, "UTF-8 is read a byte at a time");
    const auto at = [p](std::size_t index) { return Detail::utf8_byte(p[index]); };
    std::size_t i = 0;
    while (i < n) {
        const std::uint32_t b0 = at(i);
        if (b0 <= 0x7FU) {
            i += 1U;
        } else if ((b0 >= 0xC2U) && (b0 <= 0xDFU)) {
            if ((i + 1U) >= n) {
                return false;
            }
            const std::uint32_t b1 = at(i + 1U);
            if ((b1 < 0x80U) || (b1 > 0xBFU)) {
                return false;
            }
            i += 2U;
        } else if ((b0 >= 0xE0U) && (b0 <= 0xEFU)) {
            if ((i + 2U) >= n) {
                return false;
            }
            const std::uint32_t b1 = at(i + 1U);
            const std::uint32_t b2 = at(i + 2U);
            // Per RFC 3629 §4: E0 disallows overlong (b1 < 0xA0); ED
            // disallows surrogate (b1 > 0x9F = 0xA0..0xBF excluded).
            const std::uint32_t b1_min = (b0 == 0xE0U) ? 0xA0U : 0x80U;
            const std::uint32_t b1_max = (b0 == 0xEDU) ? 0x9FU : 0xBFU;
            if ((b1 < b1_min) || (b1 > b1_max)) {
                return false;
            }
            if ((b2 < 0x80U) || (b2 > 0xBFU)) {
                return false;
            }
            i += 3U;
        } else if ((b0 >= 0xF0U) && (b0 <= 0xF4U)) {
            if ((i + 3U) >= n) {
                return false;
            }
            const std::uint32_t b1 = at(i + 1U);
            const std::uint32_t b2 = at(i + 2U);
            const std::uint32_t b3 = at(i + 3U);
            // F0 disallows overlong (b1 < 0x90); F4 caps at U+10FFFF
            // (b1 > 0x8F = 0x90..0xBF excluded).
            const std::uint32_t b1_min = (b0 == 0xF0U) ? 0x90U : 0x80U;
            const std::uint32_t b1_max = (b0 == 0xF4U) ? 0x8FU : 0xBFU;
            if ((b1 < b1_min) || (b1 > b1_max)) {
                return false;
            }
            if ((b2 < 0x80U) || (b2 > 0xBFU)) {
                return false;
            }
            if ((b3 < 0x80U) || (b3 > 0xBFU)) {
                return false;
            }
            i += 4U;
        } else {
            // Lead bytes 0x80..0xC1 (continuation in lead position +
            // overlong 1-byte) and 0xF5..0xFF (above U+10FFFF) reject.
            return false;
        }
    }
    return true;
}

/// Whether the `n` bytes at `p` are well-formed UTF-8.
[[nodiscard]] inline bool is_valid_utf8(const std::uint8_t *p, std::size_t n) noexcept {
    return is_well_formed_utf8(p, n);
}

/// Whether `code_point` is a Unicode scalar value: no surrogate
/// (U+D800..U+DFFF) and not past U+10FFFF (The Unicode Standard, chapter 3,
/// D76).
[[nodiscard]] constexpr bool is_unicode_scalar(std::uint32_t code_point) noexcept {
    return (code_point < 0xD800U) || ((code_point > 0xDFFFU) && (code_point <= 0x10FFFFU));
}

/// The UTF-8 of one Unicode scalar value: `size` bytes, one to four, at the
/// front of `bytes`.
struct EncodedScalar {
    std::array<char, 4> bytes{};
    std::size_t size{0U};
};

/// The UTF-8 of `scalar` (RFC 3629, section 3), which is a Unicode scalar value
/// (`is_unicode_scalar`).
[[nodiscard]] constexpr EncodedScalar encode_utf8(std::uint32_t scalar) noexcept {
    const auto byte = [](std::uint32_t lead, std::uint32_t bits) {
        return std::char_traits<char>::to_char_type(static_cast<std::char_traits<char>::int_type>(lead | bits));
    };
    const auto follow = [byte](std::uint32_t bits) { return byte(0x80U, bits & 0x3FU); };
    if (scalar < 0x80U) {
        return EncodedScalar{std::array<char, 4>{{byte(0U, scalar)}}, 1U};
    }
    if (scalar < 0x800U) {
        return EncodedScalar{std::array<char, 4>{{byte(0xC0U, scalar >> 6U), follow(scalar)}}, 2U};
    }
    if (scalar < 0x10000U) {
        return EncodedScalar{std::array<char, 4>{{byte(0xE0U, scalar >> 12U), follow(scalar >> 6U), follow(scalar)}},
                             3U};
    }
    return EncodedScalar{
        std::array<char, 4>{{byte(0xF0U, scalar >> 18U), follow(scalar >> 12U), follow(scalar >> 6U), follow(scalar)}},
        4U};
}

}  // namespace SCE::Forge

#endif  // SCE_CPP_SCE_FORGE_UTF8_H
