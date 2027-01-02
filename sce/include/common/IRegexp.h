// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#ifndef SCE_CPP_COMMON_I_REGEXP_H
#define SCE_CPP_COMMON_I_REGEXP_H

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

#include "sce/forge/algorithm.h"

namespace SCE::Common {

/**
 * @brief A regular expression supplied at run time, checked where it enters (docs/adr/0149, D3)
 *
 * A value of `regexp[N]` is a text of at most N UTF-8 bytes that is an I-Regexp (RFC 9485)
 * whose Thompson automaton has at most the build's `regexp_nfa_states` states. The automaton
 * is counted from the text alone, without being built: one state per character, dot or class,
 * one split per alternative, `?`, `*` and `+`, every counted repetition expanded, and one
 * accepting state. A class is one state whatever its ranges, so the check reads no Unicode
 * data, and a value made under one Unicode version is one under every later one.
 *
 * The reading and the count are sce-rust-regexp's `check` (`backends/rust/regexp`), the one
 * every runtime's reader is held to by tests/json_text/payload_refusal.json. Matching a text
 * against a value is the Rust lane's (docs/adr/0149, D6); this lane holds, receives, sends and
 * saves one.
 */
class IRegexp {
public:
    /** @brief What the check found: the states of the automaton, or the byte where the grammar stops */
    struct Verdict {
        /** @brief Whether the text is an I-Regexp */
        bool valid = false;
        /** @brief Its automaton's states, the accepting state among them, held at `kCeiling` past it */
        uint64_t states = 0U;
        /** @brief The byte of the text where RFC 9485's grammar stops, for a text that is none */
        size_t stop = 0U;
    };

    /** @brief Where a count stops: past every bound a build names */
    static constexpr uint64_t kCeiling = uint64_t{1U} << 62U;

    /**
     * @brief Why `verdict` is no value of a type whose automaton has at most `states` states,
     * as a refusal says it after the value's path; empty for a value that is one
     */
    static std::string why(const Verdict &verdict, uint64_t states) {
        if (!verdict.valid) {
            return "is no I-Regexp (RFC 9485): its grammar stops at byte " + std::to_string(verdict.stop);
        }
        if (verdict.states > states) {
            return "is a regular expression of " + std::to_string(verdict.states) + " states, past the " +
                   std::to_string(states) + " its type holds";
        }
        return {};
    }

    /**
     * @brief `regexp(t)` (docs/adr/0149, D3): `text` made a value of `regexp[N]` held to `states`,
     * the build's `regexp_nfa_states`, or why it is none
     *
     * By the check a decode of a field of the type runs, so a value is made exactly where a
     * delivery of the same text is read: a text that is no I-Regexp fails `invalid-regexp`, and
     * one past `states` fails `regexp-too-large`. The build proves the text within the bound N.
     */
    static SCE::Forge::AlgorithmResult<std::string> made(std::string_view text, uint64_t states) {
        const Verdict verdict = check(text);
        if (!verdict.valid) {
            return SCE::Forge::AlgorithmResult<std::string>::failure(SCE::Forge::AlgorithmError::InvalidRegexp);
        }
        if (verdict.states > states) {
            return SCE::Forge::AlgorithmResult<std::string>::failure(SCE::Forge::AlgorithmError::RegexpTooLarge);
        }
        return SCE::Forge::AlgorithmResult<std::string>::success(std::string(text));
    }

    /** @brief `text` read by RFC 9485's grammar (section 3), and its automaton's states counted */
    static Verdict check(std::string_view text) {
        Reader reader(text);
        std::vector<Group> frames;
        Group group;
        while (!reader.end()) {
            const char32_t c = reader.peek();
            const size_t at = reader.at;
            uint64_t atom = 1U;
            if (c == U'|') {
                reader.bump();
                group.alternative();
                continue;
            }
            if (c == U'(') {
                reader.bump();
                frames.push_back(group);
                group = Group{};
                continue;
            }
            if (c == U')') {
                if (frames.empty()) {
                    return stopped(reader.offset(at));
                }
                reader.bump();
                atom = group.close();
                group = frames.back();
                frames.pop_back();
            } else if ((c == U'*') || (c == U'+') || (c == U'?') || (c == U'{') || (c == U']') || (c == U'}')) {
                return stopped(reader.offset(at));
            } else if (c == U'[') {
                if (!reader.classExpr()) {
                    return stopped(reader.stop);
                }
            } else if (c == U'\\') {
                if (!reader.escape()) {
                    return stopped(reader.stop);
                }
            } else {
                reader.bump();
            }
            if (!reader.piece(atom)) {
                return stopped(reader.stop);
            }
            group.branch = add(group.branch, atom);
        }
        if (!frames.empty()) {
            return stopped(reader.offset(reader.at));
        }
        Verdict verdict;
        verdict.valid = true;
        verdict.states = add(group.close(), uint64_t{1U});
        return verdict;
    }

private:
    static uint64_t add(uint64_t a, uint64_t b) {
        const uint64_t sum = a + b;
        return (sum < kCeiling) ? sum : kCeiling;
    }

    static uint64_t times(uint64_t a, uint64_t b) {
        if ((a == 0U) || (b == 0U)) {
            return uint64_t{0U};
        }
        return (a > (kCeiling / b)) ? kCeiling : add(a * b, uint64_t{0U});
    }

    static Verdict stopped(size_t at) {
        Verdict verdict;
        verdict.stop = at;
        return verdict;
    }

    /** One group while it is open: the states of its alternatives read so far, and of its branch */
    struct Group {
        bool hasAlternatives = false;
        uint64_t alternatives = 0U;
        uint64_t branch = 0U;

        void alternative() {
            alternatives = close();
            hasAlternatives = true;
            branch = 0U;
        }

        uint64_t close() const {
            return hasAlternatives ? add(add(alternatives, branch), uint64_t{1U}) : branch;
        }
    };

    /** The text's code points, each with the byte it starts at, and where the reading stands */
    struct Reader {
        std::vector<char32_t> points;
        std::vector<size_t> starts;
        size_t at = 0U;
        size_t stop = 0U;

        explicit Reader(std::string_view text) {
            size_t byte = 0U;
            while (byte < text.size()) {
                const uint32_t lead = byteAt(text, byte);
                const size_t width = (lead < 0x80U)   ? size_t{1U}
                                     : (lead < 0xE0U) ? size_t{2U}
                                     : (lead < 0xF0U) ? size_t{3U}
                                                      : size_t{4U};
                uint32_t point = (width == 1U)   ? lead
                                 : (width == 2U) ? (lead & 0x1FU)
                                 : (width == 3U) ? (lead & 0x0FU)
                                                 : (lead & 0x07U);
                const size_t past = std::min(byte + width, text.size());
                for (size_t i = byte + 1U; i < past; ++i) {
                    point = (point << 6U) | (byteAt(text, i) & 0x3FU);
                }
                points.push_back(std::char_traits<char32_t>::to_char_type(point));
                starts.push_back(byte);
                byte += width;
            }
            starts.push_back(text.size());
        }

        /** The byte of `text` at `index`, as the number it holds */
        static uint32_t byteAt(std::string_view text, size_t index) {
            return static_cast<uint32_t>(std::char_traits<char>::to_int_type(text[index]));
        }

        bool end() const {
            return at >= points.size();
        }

        /** The code point `ahead` past the one the reading stands at; 0 past the end, which no text holds */
        char32_t peek(size_t ahead = size_t{0U}) const {
            return ((at + ahead) < points.size()) ? points[at + ahead] : U'\0';
        }

        bool has(size_t ahead = size_t{0U}) const {
            return (at + ahead) < points.size();
        }

        void bump() {
            if (!end()) {
                ++at;
            }
        }

        size_t offset(size_t point) const {
            return starts[(point < starts.size()) ? point : (starts.size() - 1U)];
        }

        bool fail(size_t point) {
            stop = offset(point);
            return false;
        }

        bool expect(char32_t want) {
            if (has() && (peek() == want)) {
                bump();
                return true;
            }
            return fail(at);
        }

        /** A SingleCharEsc, from the character after its backslash, into `out` */
        bool single(char32_t &out) {
            const size_t from = at;
            if (!has()) {
                return fail(from);
            }
            const char32_t c = peek();
            // The characters that stand for themselves after a backslash.
            if (std::u32string_view(U"()*+-.?[\\]^{|}").find(c) != std::u32string_view::npos) {
                out = c;
            } else if (c == U'n') {
                out = U'\n';
            } else if (c == U'r') {
                out = U'\r';
            } else if (c == U't') {
                out = U'\t';
            } else {
                return fail(from);
            }
            bump();
            return true;
        }

        /** The second letters of the General Category values the group `major` holds; null for no group */
        static const char32_t *minors(char32_t major) {
            if (major == U'L') {
                return U"lmotu";
            }
            if (major == U'M') {
                return U"cen";
            }
            if (major == U'N') {
                return U"dlo";
            }
            if (major == U'P') {
                return U"cdefios";
            }
            if (major == U'Z') {
                return U"lps";
            }
            if (major == U'S') {
                return U"ckmo";
            }
            if (major == U'C') {
                return U"cfno";
            }
            return nullptr;
        }

        /** A catEsc or complEsc, from its `p` or `P` */
        bool category() {
            bump();
            if (!expect(U'{')) {
                return false;
            }
            const char32_t *named = has() ? minors(peek()) : nullptr;
            if (named == nullptr) {
                return fail(at);
            }
            bump();
            if (!has() || (peek() != U'}')) {
                if (!has() || (std::u32string_view(named).find(peek()) == std::u32string_view::npos)) {
                    return fail(at);
                }
                bump();
            }
            return expect(U'}');
        }

        /** An escape outside a class, from its backslash */
        bool escape() {
            bump();
            if (has() && ((peek() == U'p') || (peek() == U'P'))) {
                return category();
            }
            char32_t ignored = U'\0';
            return single(ignored);
        }

        /** A CCchar into `out`: any character but `[`, `]`, `-` and the backslash, or a SingleCharEsc */
        bool classChar(char32_t &out) {
            const size_t from = at;
            if (!has()) {
                return fail(from);
            }
            const char32_t c = peek();
            if ((c == U'[') || (c == U']') || (c == U'-')) {
                return fail(from);
            }
            bump();
            if (c == U'\\') {
                return single(out);
            }
            out = c;
            return true;
        }

        /** A charClassExpr, from its `[` to its `]` */
        bool classExpr() {
            bump();
            if (has() && (peek() == U'^')) {
                bump();
            }
            size_t items = 0U;
            if (has() && (peek() == U'-')) {
                bump();
                ++items;
            }
            while (true) {
                const size_t from = at;
                if (has() && (peek() == U']')) {
                    if (items == 0U) {
                        return fail(from);
                    }
                    bump();
                    return true;
                }
                if (has() && (peek() == U'-')) {
                    // A hyphen that ends no range stands last.
                    bump();
                    if (!has() || (peek() != U']')) {
                        return fail(at);
                    }
                } else if (has() && (peek() == U'\\') && has(size_t{1U}) &&
                           ((peek(size_t{1U}) == U'p') || (peek(size_t{1U}) == U'P'))) {
                    bump();
                    if (!category()) {
                        return false;
                    }
                    ++items;
                } else {
                    char32_t first = U'\0';
                    if (!classChar(first)) {
                        return false;
                    }
                    if (has() && (peek() == U'-') && has(size_t{1U}) && (peek(size_t{1U}) != U']')) {
                        bump();
                        char32_t last = U'\0';
                        if (!classChar(last)) {
                            return false;
                        }
                        if (std::char_traits<char32_t>::lt(last, first)) {
                            return fail(from);
                        }
                    }
                    ++items;
                }
            }
        }

        /** A QuantExact: its value, held at `kCeiling` past it, and its digits past any leading zero */
        bool count(uint64_t &value, std::u32string &digits) {
            const size_t from = at;
            // The digits of a decimal number, each at its value.
            constexpr std::u32string_view kDecimalDigits = U"0123456789";
            value = 0U;
            digits.clear();
            while (has() && (kDecimalDigits.find(peek()) != std::u32string_view::npos)) {
                const char32_t digit = peek();
                value = add(times(value, uint64_t{10U}), static_cast<uint64_t>(kDecimalDigits.find(digit)));
                if (!digits.empty() || (digit != U'0')) {
                    digits += digit;
                }
                bump();
            }
            return (at == from) ? fail(at) : true;
        }

        static bool less(const std::u32string &a, const std::u32string &b) {
            return (a.size() < b.size()) || ((a.size() == b.size()) && (a < b));
        }

        /** The atom of `atom` states read, with the quantifier after it; `atom` becomes the piece's */
        bool piece(uint64_t &atom) {
            const size_t from = at;
            if (!has()) {
                return true;
            }
            const char32_t c = peek();
            if ((c == U'*') || (c == U'+') || (c == U'?')) {
                bump();
                atom = (atom == 0U) ? uint64_t{0U} : add(atom, uint64_t{1U});
                return true;
            }
            if (c != U'{') {
                return true;
            }
            bump();
            uint64_t low = 0U;
            std::u32string lowDigits;
            if (!count(low, lowDigits)) {
                return false;
            }
            uint64_t high = low;
            std::u32string highDigits = lowDigits;
            bool bounded = true;
            if (has() && (peek() == U',')) {
                bump();
                // A comma with no number after it states no most.
                bounded = !(has() && (peek() == U'}'));
                if (bounded && !count(high, highDigits)) {
                    return false;
                }
            }
            if (!expect(U'}')) {
                return false;
            }
            if (bounded && less(highDigits, lowDigits)) {
                return fail(from);
            }
            if (atom == 0U) {
                return true;
            }
            // Expanded: the least count of copies, then one optional copy for each more up to
            // the most, or one split that repeats the last copy where there is no most.
            const uint64_t copies = bounded ? high : ((low > 1U) ? low : uint64_t{1U});
            if (copies == 0U) {
                atom = 0U;
                return true;
            }
            atom = add(times(copies, atom), bounded ? (high - low) : uint64_t{1U});
            return true;
        }
    };
};

}  // namespace SCE::Common

#endif  // SCE_CPP_COMMON_I_REGEXP_H
