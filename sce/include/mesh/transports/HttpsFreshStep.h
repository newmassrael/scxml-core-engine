// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The freshness step of the Mesh binding over HTTP over numbers alone
// (docs/adr/0117, D4; docs/adr/0181, D6): which step's value a server takes,
// which value a client signs, when a client that was refused signs again at
// once, and which step the text of a value names. Each function restates one
// of the Rust host core's (backends/rust/mesh/src/https/fresh_step.rs, proved
// by Verus, and freshness::step_of), and is held to it by the corpus
// tests/mesh_corpora/https_fresh_step_corpus.json, which the Rust rules write and
// tests/mesh/HttpsFreshStepTest.cpp replays. The restatement is not proved:
// below the corpus's bounds the domain is exhaustive, so a rule here that
// differs anywhere in it is red there.

#pragma once

#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <string_view>

namespace SCE::Mesh::Https::FreshStep {

/// Whether a value made for `step` is taken at the step `present`: the
/// present one, or the one before it. A value of a step that has not come is
/// known to nobody (the server makes it), and one older than the step before
/// is refused.
inline bool admitted(std::uint64_t present, std::uint64_t step) {
    return step == present || (present >= 1 && step == present - 1);
}

/// The value a client signs, by what it knows of it: the step it was made for
/// (none before the first was given), and how many values other than the one
/// held were given so far, the generation of the one held. A request records
/// the generation it signed.
struct Held {
    std::optional<std::uint64_t> step;
    std::uint64_t generation = 0;

    /// A client that was given no value: its requests sign none.
    static Held nothing() {
        return Held{};
    }

    /// An answer that the client took gave a value made for `made`, `other`
    /// when its text is not the one held: whether the client signs it from now
    /// on. It does when it is another value and no older than the one held, so
    /// that an answer that arrives late puts back no value a later one
    /// replaced; a value of the same step that is another is the server's
    /// present one under a key it drew again, and is taken.
    bool give(std::uint64_t made, bool other) {
        if (!other || generation == std::numeric_limits<std::uint64_t>::max()) {
            return false;
        }
        if (step && *step > made) {
            return false;
        }
        step = made;
        generation += 1;
        return true;
    }

    /// A refusal answered a request that signed the value of generation
    /// `sent`: whether its lane signs again at once, which it does when it
    /// holds a value other than the one refused. One that holds nothing newer
    /// waits, so that a server that refuses what it gave is not asked again and
    /// again without a pause.
    bool againAtOnce(std::uint64_t sent) const {
        return sent < generation;
    }

    bool operator==(const Held &other) const {
        return step == other.step && generation == other.generation;
    }
};

/// The step a value was made for, read from its text: none for a text that is
/// not a value of the profile, which is a step in decimal of at most twenty
/// digits that fits 64 bits, a `.`, and a tag of 32 bytes in base64url
/// without padding (43 characters, the last of which leaves no bit set past
/// the 32 bytes). Space around the text is not part of it.
inline std::optional<std::uint64_t> stepOf(std::string_view value) {
    constexpr std::string_view kSpace = " \t\r\n\v\f";
    const std::size_t begin = value.find_first_not_of(kSpace);
    if (begin == std::string_view::npos) {
        return std::nullopt;
    }
    value = value.substr(begin, value.find_last_not_of(kSpace) - begin + 1);
    const std::size_t dot = value.find('.');
    if (dot == std::string_view::npos) {
        return std::nullopt;
    }
    const std::string_view digits = value.substr(0, dot);
    const std::string_view tag = value.substr(dot + 1);
    if (digits.empty() || digits.size() > 20) {
        return std::nullopt;
    }
    std::uint64_t made = 0;
    constexpr std::uint64_t kMax = std::numeric_limits<std::uint64_t>::max();
    for (const char c : digits) {
        if (c < '0' || c > '9') {
            return std::nullopt;
        }
        const auto digit = static_cast<std::uint64_t>(c - '0');
        if (made > (kMax - digit) / 10) {
            return std::nullopt;
        }
        made = made * 10 + digit;
    }
    // 32 bytes are 43 characters of six bits; the last carries two bits past
    // them, which a value of the profile leaves clear.
    constexpr std::size_t kTagCharacters = 43;
    if (tag.size() != kTagCharacters) {
        return std::nullopt;
    }
    int last = 0;
    for (const char c : tag) {
        if (c >= 'A' && c <= 'Z') {
            last = c - 'A';
        } else if (c >= 'a' && c <= 'z') {
            last = c - 'a' + 26;
        } else if (c >= '0' && c <= '9') {
            last = c - '0' + 52;
        } else if (c == '-') {
            last = 62;
        } else if (c == '_') {
            last = 63;
        } else {
            return std::nullopt;
        }
    }
    if ((last & 0x3) != 0) {
        return std::nullopt;
    }
    return made;
}

}  // namespace SCE::Mesh::Https::FreshStep
