// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#ifndef SCE_CPP_COMMON_I_REGEXP_H
#define SCE_CPP_COMMON_I_REGEXP_H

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
        uint64_t states = 0;
        /** @brief The byte of the text where RFC 9485's grammar stops, for a text that is none */
        size_t stop = 0;
    };

    /** @brief Where a count stops: past every bound a build names */
    static constexpr uint64_t kCeiling = uint64_t{1} << 62;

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
            const uint32_t c = reader.peek();
            const size_t at = reader.at;
            uint64_t atom = 1;
            if (c == '|') {
                reader.bump();
                group.alternative();
                continue;
            }
            if (c == '(') {
                reader.bump();
                frames.push_back(group);
                group = Group{};
                continue;
            }
            if (c == ')') {
                if (frames.empty()) {
                    return stopped(reader.offset(at));
                }
                reader.bump();
                atom = group.close();
                group = frames.back();
                frames.pop_back();
            } else if (c == '*' || c == '+' || c == '?' || c == '{' || c == ']' || c == '}') {
                return stopped(reader.offset(at));
            } else if (c == '[') {
                if (!reader.classExpr()) {
                    return stopped(reader.stop);
                }
            } else if (c == '\\') {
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
        verdict.states = add(group.close(), 1);
        return verdict;
    }

private:
    static uint64_t add(uint64_t a, uint64_t b) {
        const uint64_t sum = a + b;
        return sum < kCeiling ? sum : kCeiling;
    }

    static uint64_t times(uint64_t a, uint64_t b) {
        if (a == 0 || b == 0) {
            return 0;
        }
        return a > kCeiling / b ? kCeiling : add(a * b, 0);
    }

    static Verdict stopped(size_t at) {
        Verdict verdict;
        verdict.stop = at;
        return verdict;
    }

    /** One group while it is open: the states of its alternatives read so far, and of its branch */
    struct Group {
        bool hasAlternatives = false;
        uint64_t alternatives = 0;
        uint64_t branch = 0;

        void alternative() {
            alternatives = close();
            hasAlternatives = true;
            branch = 0;
        }

        uint64_t close() const {
            return hasAlternatives ? add(add(alternatives, branch), 1) : branch;
        }
    };

    /** The text's code points, each with the byte it starts at, and where the reading stands */
    struct Reader {
        std::vector<uint32_t> points;
        std::vector<size_t> starts;
        size_t at = 0;
        size_t stop = 0;

        explicit Reader(std::string_view text) {
            size_t byte = 0;
            while (byte < text.size()) {
                const auto lead = static_cast<unsigned char>(text[byte]);
                const size_t width = lead < 0x80 ? 1 : lead < 0xE0 ? 2 : lead < 0xF0 ? 3 : 4;
                uint32_t point = width == 1   ? lead
                                 : width == 2 ? (lead & 0x1Fu)
                                 : width == 3 ? (lead & 0x0Fu)
                                              : (lead & 0x07u);
                for (size_t i = 1; i < width && byte + i < text.size(); ++i) {
                    point = (point << 6) | (static_cast<unsigned char>(text[byte + i]) & 0x3Fu);
                }
                points.push_back(point);
                starts.push_back(byte);
                byte += width;
            }
            starts.push_back(text.size());
        }

        bool end() const {
            return at >= points.size();
        }

        /** The code point `ahead` past the one the reading stands at; 0 past the end, which no text holds */
        uint32_t peek(size_t ahead = 0) const {
            return at + ahead < points.size() ? points[at + ahead] : 0;
        }

        bool has(size_t ahead = 0) const {
            return at + ahead < points.size();
        }

        void bump() {
            if (!end()) {
                ++at;
            }
        }

        size_t offset(size_t point) const {
            return starts[point < starts.size() ? point : starts.size() - 1];
        }

        bool fail(size_t point) {
            stop = offset(point);
            return false;
        }

        bool expect(uint32_t want) {
            if (has() && peek() == want) {
                bump();
                return true;
            }
            return fail(at);
        }

        /** A SingleCharEsc, from the character after its backslash, into `out` */
        bool single(uint32_t &out) {
            const size_t from = at;
            if (!has()) {
                return fail(from);
            }
            const uint32_t c = peek();
            switch (c) {
            case '(':
            case ')':
            case '*':
            case '+':
            case '-':
            case '.':
            case '?':
            case '[':
            case '\\':
            case ']':
            case '^':
            case '{':
            case '|':
            case '}':
                out = c;
                break;
            case 'n':
                out = 0x0A;
                break;
            case 'r':
                out = 0x0D;
                break;
            case 't':
                out = 0x09;
                break;
            default:
                return fail(from);
            }
            bump();
            return true;
        }

        /** The second letters of the General Category values the group `major` holds; null for no group */
        static const char *minors(uint32_t major) {
            switch (major) {
            case 'L':
                return "lmotu";
            case 'M':
                return "cen";
            case 'N':
                return "dlo";
            case 'P':
                return "cdefios";
            case 'Z':
                return "lps";
            case 'S':
                return "ckmo";
            case 'C':
                return "cfno";
            default:
                return nullptr;
            }
        }

        /** A catEsc or complEsc, from its `p` or `P` */
        bool category() {
            bump();
            if (!expect('{')) {
                return false;
            }
            const char *named = has() ? minors(peek()) : nullptr;
            if (named == nullptr) {
                return fail(at);
            }
            bump();
            if (!has() || peek() != '}') {
                if (!has() || peek() > 0x7F ||
                    std::string_view(named).find(static_cast<char>(peek())) == std::string_view::npos) {
                    return fail(at);
                }
                bump();
            }
            return expect('}');
        }

        /** An escape outside a class, from its backslash */
        bool escape() {
            bump();
            if (has() && (peek() == 'p' || peek() == 'P')) {
                return category();
            }
            uint32_t ignored = 0;
            return single(ignored);
        }

        /** A CCchar into `out`: any character but `[`, `]`, `-` and the backslash, or a SingleCharEsc */
        bool classChar(uint32_t &out) {
            const size_t from = at;
            if (!has()) {
                return fail(from);
            }
            const uint32_t c = peek();
            if (c == '[' || c == ']' || c == '-') {
                return fail(from);
            }
            bump();
            if (c == '\\') {
                return single(out);
            }
            out = c;
            return true;
        }

        /** A charClassExpr, from its `[` to its `]` */
        bool classExpr() {
            bump();
            if (has() && peek() == '^') {
                bump();
            }
            size_t items = 0;
            if (has() && peek() == '-') {
                bump();
                ++items;
            }
            for (;;) {
                const size_t from = at;
                if (has() && peek() == ']') {
                    if (items == 0) {
                        return fail(from);
                    }
                    bump();
                    return true;
                }
                if (has() && peek() == '-') {
                    // A hyphen that ends no range stands last.
                    bump();
                    if (!has() || peek() != ']') {
                        return fail(at);
                    }
                } else if (has() && peek() == '\\' && has(1) && (peek(1) == 'p' || peek(1) == 'P')) {
                    bump();
                    if (!category()) {
                        return false;
                    }
                    ++items;
                } else {
                    uint32_t first = 0;
                    if (!classChar(first)) {
                        return false;
                    }
                    if (has() && peek() == '-' && has(1) && peek(1) != ']') {
                        bump();
                        uint32_t last = 0;
                        if (!classChar(last)) {
                            return false;
                        }
                        if (last < first) {
                            return fail(from);
                        }
                    }
                    ++items;
                }
            }
        }

        /** A QuantExact: its value, held at `kCeiling` past it, and its digits past any leading zero */
        bool count(uint64_t &value, std::string &digits) {
            const size_t from = at;
            value = 0;
            digits.clear();
            while (has() && peek() >= '0' && peek() <= '9') {
                const auto digit = static_cast<char>(peek());
                value = add(times(value, 10), static_cast<uint64_t>(digit - '0'));
                if (!digits.empty() || digit != '0') {
                    digits += digit;
                }
                bump();
            }
            return at == from ? fail(at) : true;
        }

        static bool less(const std::string &a, const std::string &b) {
            return a.size() < b.size() || (a.size() == b.size() && a < b);
        }

        /** The atom of `atom` states read, with the quantifier after it; `atom` becomes the piece's */
        bool piece(uint64_t &atom) {
            const size_t from = at;
            if (!has()) {
                return true;
            }
            const uint32_t c = peek();
            if (c == '*' || c == '+' || c == '?') {
                bump();
                atom = atom == 0 ? 0 : add(atom, 1);
                return true;
            }
            if (c != '{') {
                return true;
            }
            bump();
            uint64_t low = 0;
            std::string lowDigits;
            if (!count(low, lowDigits)) {
                return false;
            }
            uint64_t high = low;
            std::string highDigits = lowDigits;
            bool bounded = true;
            if (has() && peek() == ',') {
                bump();
                if (has() && peek() == '}') {
                    bounded = false;
                } else if (!count(high, highDigits)) {
                    return false;
                }
            }
            if (!expect('}')) {
                return false;
            }
            if (bounded && less(highDigits, lowDigits)) {
                return fail(from);
            }
            if (atom == 0) {
                return true;
            }
            // Expanded: the least count of copies, then one optional copy for each more up to
            // the most, or one split that repeats the last copy where there is no most.
            const uint64_t copies = bounded ? high : (low > 1 ? low : 1);
            if (copies == 0) {
                atom = 0;
                return true;
            }
            atom = add(times(copies, atom), bounded ? high - low : 1);
            return true;
        }
    };
};

}  // namespace SCE::Common

#endif  // SCE_CPP_COMMON_I_REGEXP_H
