/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * A regular expression supplied at run time, checked where it enters (docs/adr/0149, D3).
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
 *
 * Header-only, as the payload reader that calls it is, and for the same reason: it calls no
 * library function and allocates nothing (docs/adr/0110, D1). A group open while the text is
 * read is one frame of an array the caller hands, as sce-rust-regexp holds it: one frame for
 * each byte of the text is enough, since every open group stands at a byte of its own.
 *
 * Block comments, as `sce/portability.h` has them, so the header parses under every standard
 * a consumer may compile it with.
 */
#ifndef SCE_IREGEXP_H
#define SCE_IREGEXP_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/text.h"

#if defined(__cplusplus)
extern "C" {
#endif

/* Where a count stops: past every bound a build names, so a count that reaches it is past
 * the bound whatever its exact value. */
#define SCE_IREGEXP_CEILING (UINT64_C(1) << 62)

/* No code point: what the reader sees past the end of the text. */
#define SCE_IREGEXP_END UINT32_MAX

/* One group while it is open: the states of its alternatives read so far, with the splits
 * between them, and of the branch being read. */
typedef struct {
    uint64_t alternatives;
    uint64_t branch;
    bool has_alternatives;
} sce_iregexp_frame_t;

/* What a check found. */
typedef enum {
    /* An I-Regexp; its automaton's states are counted. */
    SCE_IREGEXP_VALID = 0,
    /* No I-Regexp: RFC 9485's grammar stops at a byte of the text. */
    SCE_IREGEXP_INVALID = 1,
    /* The frames the caller handed are fewer than the groups the text opens at once. */
    SCE_IREGEXP_SHORT = 2
} sce_iregexp_outcome_t;

typedef struct {
    const unsigned char *text;
    size_t n;
    size_t at;
    size_t stop;
    bool stopped;
} sce_iregexp_reader_t;

static inline uint64_t sce_iregexp_add(uint64_t a, uint64_t b) {
    return a + b < SCE_IREGEXP_CEILING ? a + b : SCE_IREGEXP_CEILING;
}

static inline uint64_t sce_iregexp_times(uint64_t a, uint64_t b) {
    if (a == 0u || b == 0u) {
        return 0u;
    }
    return a > SCE_IREGEXP_CEILING / b ? SCE_IREGEXP_CEILING : sce_iregexp_add(a * b, 0u);
}

static inline uint64_t sce_iregexp_close(const sce_iregexp_frame_t *group) {
    return group->has_alternatives ? sce_iregexp_add(sce_iregexp_add(group->alternatives, group->branch), 1u)
                                   : group->branch;
}

/* The code point `ahead` past the one the reading stands at, or SCE_IREGEXP_END. */
static inline uint32_t sce_iregexp_peek(const sce_iregexp_reader_t *r, size_t ahead) {
    size_t at = r->at;
    uint32_t point = SCE_IREGEXP_END;
    for (size_t i = 0u; i <= ahead; ++i) {
        if (at >= r->n) {
            return SCE_IREGEXP_END;
        }
        point = sce_utf8_next_code_point(r->text, r->n, &at);
    }
    return point;
}

static inline void sce_iregexp_bump(sce_iregexp_reader_t *r) {
    if (r->at < r->n) {
        (void)sce_utf8_next_code_point(r->text, r->n, &r->at);
    }
}

/* The grammar stops at the byte `at`; false, for the caller to answer. */
static inline bool sce_iregexp_fail(sce_iregexp_reader_t *r, size_t at) {
    r->stop = at;
    r->stopped = true;
    return false;
}

static inline bool sce_iregexp_expect(sce_iregexp_reader_t *r, uint32_t want) {
    if (sce_iregexp_peek(r, 0u) != want) {
        return sce_iregexp_fail(r, r->at);
    }
    sce_iregexp_bump(r);
    return true;
}

/* A SingleCharEsc, from the character after its backslash, into `out`. */
static inline bool sce_iregexp_single(sce_iregexp_reader_t *r, uint32_t *out) {
    const uint32_t c = sce_iregexp_peek(r, 0u);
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
        *out = c;
        break;
    case 'n':
        *out = 0x0Au;
        break;
    case 'r':
        *out = 0x0Du;
        break;
    case 't':
        *out = 0x09u;
        break;
    default:
        return sce_iregexp_fail(r, r->at);
    }
    sce_iregexp_bump(r);
    return true;
}

/* The second letters of the General Category values the group `major` holds, as RFC 9485's
 * IsCategory names them; NULL for no group. */
static inline const char *sce_iregexp_minors(uint32_t major) {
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
        return NULL;
    }
}

/* A catEsc or complEsc, from its `p` or `P`. */
static inline bool sce_iregexp_category(sce_iregexp_reader_t *r) {
    sce_iregexp_bump(r);
    if (!sce_iregexp_expect(r, '{')) {
        return false;
    }
    const char *minors = sce_iregexp_minors(sce_iregexp_peek(r, 0u));
    if (minors == NULL) {
        return sce_iregexp_fail(r, r->at);
    }
    sce_iregexp_bump(r);
    const uint32_t minor = sce_iregexp_peek(r, 0u);
    if (minor != '}') {
        bool named = false;
        for (const char *m = minors; *m != '\0'; ++m) {
            named = named || (uint32_t)(unsigned char)*m == minor;
        }
        if (!named) {
            return sce_iregexp_fail(r, r->at);
        }
        sce_iregexp_bump(r);
    }
    return sce_iregexp_expect(r, '}');
}

/* An escape outside a class, from its backslash. */
static inline bool sce_iregexp_escape(sce_iregexp_reader_t *r) {
    sce_iregexp_bump(r);
    const uint32_t c = sce_iregexp_peek(r, 0u);
    if (c == 'p' || c == 'P') {
        return sce_iregexp_category(r);
    }
    uint32_t ignored = 0u;
    return sce_iregexp_single(r, &ignored);
}

/* A CCchar into `out`: any character but `[`, `]`, `-` and the backslash, or a
 * SingleCharEsc. */
static inline bool sce_iregexp_class_char(sce_iregexp_reader_t *r, uint32_t *out) {
    const uint32_t c = sce_iregexp_peek(r, 0u);
    if (c == SCE_IREGEXP_END || c == '[' || c == ']' || c == '-') {
        return sce_iregexp_fail(r, r->at);
    }
    sce_iregexp_bump(r);
    if (c == '\\') {
        return sce_iregexp_single(r, out);
    }
    *out = c;
    return true;
}

/* A charClassExpr, from its `[` to its `]`. */
static inline bool sce_iregexp_class_expr(sce_iregexp_reader_t *r) {
    sce_iregexp_bump(r);
    if (sce_iregexp_peek(r, 0u) == '^') {
        sce_iregexp_bump(r);
    }
    size_t items = 0u;
    if (sce_iregexp_peek(r, 0u) == '-') {
        sce_iregexp_bump(r);
        ++items;
    }
    for (;;) {
        const size_t from = r->at;
        const uint32_t c = sce_iregexp_peek(r, 0u);
        if (c == ']') {
            if (items == 0u) {
                return sce_iregexp_fail(r, from);
            }
            sce_iregexp_bump(r);
            return true;
        }
        if (c == '-') {
            /* A hyphen that ends no range stands last. */
            sce_iregexp_bump(r);
            if (sce_iregexp_peek(r, 0u) != ']') {
                return sce_iregexp_fail(r, r->at);
            }
        } else if (c == '\\' && (sce_iregexp_peek(r, 1u) == 'p' || sce_iregexp_peek(r, 1u) == 'P')) {
            sce_iregexp_bump(r);
            if (!sce_iregexp_category(r)) {
                return false;
            }
            ++items;
        } else {
            uint32_t first = 0u;
            if (!sce_iregexp_class_char(r, &first)) {
                return false;
            }
            const uint32_t next = sce_iregexp_peek(r, 1u);
            if (sce_iregexp_peek(r, 0u) == '-' && next != SCE_IREGEXP_END && next != ']') {
                sce_iregexp_bump(r);
                uint32_t last = 0u;
                if (!sce_iregexp_class_char(r, &last)) {
                    return false;
                }
                if (last < first) {
                    return sce_iregexp_fail(r, from);
                }
            }
            ++items;
        }
    }
}

/* A QuantExact: its value, held at the ceiling past it, and where its digits past any
 * leading zero start and how many there are. */
static inline bool sce_iregexp_count(sce_iregexp_reader_t *r, uint64_t *value, size_t *digits_at, size_t *digits) {
    const size_t from = r->at;
    *value = 0u;
    *digits_at = r->at;
    *digits = 0u;
    for (;;) {
        const uint32_t c = sce_iregexp_peek(r, 0u);
        if (c < '0' || c > '9') {
            break;
        }
        *value = sce_iregexp_add(sce_iregexp_times(*value, 10u), (uint64_t)(c - '0'));
        if (*digits > 0u || c != '0') {
            ++*digits;
        } else {
            *digits_at = r->at + 1u;
        }
        sce_iregexp_bump(r);
    }
    return r->at == from ? sce_iregexp_fail(r, r->at) : true;
}

/* The quantifier after an atom of `*atom` states, `*atom` becoming the piece's. */
static inline bool sce_iregexp_piece(sce_iregexp_reader_t *r, uint64_t *atom) {
    const size_t from = r->at;
    const uint32_t c = sce_iregexp_peek(r, 0u);
    if (c == '*' || c == '+' || c == '?') {
        sce_iregexp_bump(r);
        *atom = *atom == 0u ? 0u : sce_iregexp_add(*atom, 1u);
        return true;
    }
    if (c != '{') {
        return true;
    }
    sce_iregexp_bump(r);
    uint64_t low = 0u;
    size_t low_at = 0u;
    size_t low_digits = 0u;
    if (!sce_iregexp_count(r, &low, &low_at, &low_digits)) {
        return false;
    }
    uint64_t high = low;
    size_t high_at = low_at;
    size_t high_digits = low_digits;
    bool bounded = true;
    if (sce_iregexp_peek(r, 0u) == ',') {
        sce_iregexp_bump(r);
        if (sce_iregexp_peek(r, 0u) == '}') {
            bounded = false;
        } else if (!sce_iregexp_count(r, &high, &high_at, &high_digits)) {
            return false;
        }
    }
    if (!sce_iregexp_expect(r, '}')) {
        return false;
    }
    /* The most below the least, compared by their digits, so a count past the ceiling is
     * ordered exactly. */
    const bool out_of_order =
        high_digits < low_digits ||
        (high_digits == low_digits &&
         sce_text_compare_n((const char *)r->text + high_at, (const char *)r->text + low_at, high_digits) < 0);
    if (bounded && out_of_order) {
        return sce_iregexp_fail(r, from);
    }
    if (*atom == 0u) {
        return true;
    }
    /* Expanded: the least count of copies, then one optional copy for each more up to the
     * most, or one split that repeats the last copy where there is no most. */
    const uint64_t copies = bounded ? high : (low > 1u ? low : 1u);
    if (copies == 0u) {
        *atom = 0u;
        return true;
    }
    *atom = sce_iregexp_add(sce_iregexp_times(copies, *atom), bounded ? high - low : 1u);
    return true;
}

/* The `n` bytes at `text` read by RFC 9485's grammar (section 3), and the states of the
 * automaton they spell counted into `*states`, the accepting state among them; or the byte
 * where the grammar stops, in `*stop`. `frames` holds the groups open at once, `frame_cap`
 * of them: as many as the text has bytes is always enough. */
static inline sce_iregexp_outcome_t sce_iregexp_check(const char *text, size_t n, sce_iregexp_frame_t *frames,
                                                      size_t frame_cap, uint64_t *states, size_t *stop) {
    sce_iregexp_reader_t reader = {(const unsigned char *)text, n, 0u, 0u, false};
    sce_iregexp_reader_t *r = &reader;
    size_t depth = 0u;
    sce_iregexp_frame_t group = {0u, 0u, false};
    while (r->at < r->n) {
        const size_t at = r->at;
        const uint32_t c = sce_iregexp_peek(r, 0u);
        uint64_t atom = 1u;
        bool ok = true;
        if (c == '|') {
            sce_iregexp_bump(r);
            group.alternatives = sce_iregexp_close(&group);
            group.has_alternatives = true;
            group.branch = 0u;
            continue;
        }
        if (c == '(') {
            if (depth == frame_cap) {
                return SCE_IREGEXP_SHORT;
            }
            sce_iregexp_bump(r);
            frames[depth++] = group;
            group.alternatives = 0u;
            group.branch = 0u;
            group.has_alternatives = false;
            continue;
        }
        if (c == ')') {
            if (depth == 0u) {
                ok = sce_iregexp_fail(r, at);
            } else {
                sce_iregexp_bump(r);
                atom = sce_iregexp_close(&group);
                group = frames[--depth];
            }
        } else if (c == '*' || c == '+' || c == '?' || c == '{' || c == ']' || c == '}') {
            ok = sce_iregexp_fail(r, at);
        } else if (c == '[') {
            ok = sce_iregexp_class_expr(r);
        } else if (c == '\\') {
            ok = sce_iregexp_escape(r);
        } else {
            sce_iregexp_bump(r);
        }
        if (!ok || !sce_iregexp_piece(r, &atom)) {
            *stop = r->stop;
            return SCE_IREGEXP_INVALID;
        }
        group.branch = sce_iregexp_add(group.branch, atom);
    }
    if (depth > 0u) {
        *stop = r->at;
        return SCE_IREGEXP_INVALID;
    }
    *states = sce_iregexp_add(sce_iregexp_close(&group), 1u);
    return SCE_IREGEXP_VALID;
}

#if defined(__cplusplus)
}
#endif

#endif /* SCE_IREGEXP_H */
