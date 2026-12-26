/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * SCE Forge — the integer arithmetic contract's runtime half.
 * See SCE_FORGE.md §3.4.1.
 *
 * An algorithm that declares `<sce:return may-fail="true">` returns its
 * `<sym>_result_t` with `ok` false and `why` naming the failure, and the
 * generator lowers each of its integer `+ - * / %` and unary `-` to one of
 * the `sce_forge_checked_<op>_<width>` helpers. A helper computes the
 * operation at the declared width, or records why it has no value there in
 * the algorithm's `sce_forge_algorithm_failure_t` and yields 0. The
 * generated body checks that record after every statement and returns the
 * failure. No helper executes an operation C leaves undefined: a division
 * by zero and a signed overflow are refused before they happen.
 *
 * An operation the author names as wrapping or saturating (`wrappingSub(a, b)`,
 * `saturatingSub(a, b)`; docs/adr/0063) has a value on every input, in a
 * `may-fail` body or not, and is lowered to one of the
 * `sce_forge_wrapping_<op>_<width>` and `sce_forge_saturating_<op>_<width>`
 * helpers, which take no failure record. So is `max(a, b)` or `min(a, b)`
 * (SCE_FORGE.md §3.4.2), lowered to `sce_forge_lattice_max_<width>` or
 * `sce_forge_lattice_min_<width>`.
 *
 * A real made an integer (`round(x)`, `floor(x)`) is lowered to
 * `sce_forge_real_round` and `sce_forge_real_floor`, which have a value on
 * every input too and call nothing from `<math.h>` (docs/adr/0110, D1).
 */

#ifndef SCE_C_FORGE_ALGORITHM_H
#define SCE_C_FORGE_ALGORITHM_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/c/forge/bytes.h"
#include "sce/text.h" /* sce_forge_bytes_view_t, which a byte string's bound is held on */

#ifdef __cplusplus
extern "C" {
#endif

/* Why a `may-fail` algorithm has no value to return. */
typedef enum {
    /* An integer result outside its declared width. */
    SCE_FORGE_ALGORITHM_OVERFLOW = 0,
    /* An integer `/` or `%` by zero. */
    SCE_FORGE_ALGORITHM_DIVIDE_BY_ZERO = 1,
    /* A buffer append past its declared capacity. */
    SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED = 2,
    /* A `<sce:require>` precondition that does not hold: an input outside
     * the algorithm's domain. */
    SCE_FORGE_ALGORITHM_PRECONDITION = 3,
    /* An index below 0 or not below its collection's length, or a code point
     * appended to a text that is no Unicode scalar value (docs/adr/0184, D3). */
    SCE_FORGE_ALGORITHM_OUT_OF_RANGE = 4,
    /* A text made a regular expression (`regexp(t)`, docs/adr/0149, D3) that
     * is no I-Regexp: RFC 9485's grammar stops in it. */
    SCE_FORGE_ALGORITHM_INVALID_REGEXP = 5,
    /* A text made a regular expression that is an I-Regexp whose Thompson
     * automaton has more states than the build's `regexp_nfa_states`. */
    SCE_FORGE_ALGORITHM_REGEXP_TOO_LARGE = 6
} sce_forge_algorithm_error_t;

/* The failure's name in the contract — the spelling every backend shares. */
static inline const char *sce_forge_algorithm_error_name(sce_forge_algorithm_error_t error) {
    switch (error) {
    case SCE_FORGE_ALGORITHM_OVERFLOW:
        return "overflow";
    case SCE_FORGE_ALGORITHM_DIVIDE_BY_ZERO:
        return "divide-by-zero";
    case SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED:
        return "capacity-exceeded";
    case SCE_FORGE_ALGORITHM_PRECONDITION:
        return "precondition";
    case SCE_FORGE_ALGORITHM_OUT_OF_RANGE:
        return "out-of-range";
    case SCE_FORGE_ALGORITHM_INVALID_REGEXP:
        return "invalid-regexp";
    case SCE_FORGE_ALGORITHM_REGEXP_TOO_LARGE:
        return "regexp-too-large";
    }
    return "overflow";
}

/*
 * The first failure a body's checked operations recorded. Later ones are
 * kept out: the statement that failed first is the one the caller learns
 * of, whatever else the same expression evaluated after it.
 */
typedef struct {
    bool failed;
    sce_forge_algorithm_error_t error;
} sce_forge_algorithm_failure_t;

static inline void sce_forge_algorithm_fail(sce_forge_algorithm_failure_t *f, sce_forge_algorithm_error_t error) {
    if (!f->failed) {
        f->failed = true;
        f->error = error;
    }
}

/*
 * Whether a list of `len` elements, which an algorithm wrote into a destination
 * (docs/adr/0082), fits the `capacity` of the variable that takes it: true when
 * it does, and false with a capacity failure recorded in `f` when it does not,
 * so the variable keeps what it held. The machine holds the same list wherever
 * it runs, whatever bound the algorithm's own destination has.
 */
static inline bool sce_forge_algorithm_held_within(sce_forge_algorithm_failure_t *f, size_t len, uint32_t capacity) {
    if (len > (size_t)capacity) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED);
        return false;
    }
    return true;
}

/*
 * `value`, handed back, when it holds no more than `capacity` UTF-8 bytes — the
 * bound a string variable of a `sce-static` machine declares — and "" with a
 * capacity failure recorded in `f` otherwise, which the statement around it
 * never uses. A C string is its bytes, so the count is `strlen`, which is what
 * every backend counts: a machine holds the same value wherever it runs.
 */
static inline const char *sce_forge_bounded_string(sce_forge_algorithm_failure_t *f, const char *value,
                                                   uint32_t capacity) {
    if (sce_text_length(value) > (size_t)capacity) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED);
        return "";
    }
    return value;
}

/*
 * `value`, handed back, when it holds no more than `capacity` bytes — the bound a
 * byte string of a `sce-static` machine declares — and an empty view with a
 * capacity failure recorded in `f` otherwise, which the statement around it never
 * uses. The view carries its length, so the count is `len`, which is what every
 * backend counts.
 */
static inline sce_forge_bytes_view_t sce_forge_bounded_bytes(sce_forge_algorithm_failure_t *f,
                                                             sce_forge_bytes_view_t value, uint32_t capacity) {
    if (value.len > (size_t)capacity) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED);
        sce_forge_bytes_view_t none = {NULL, 0};
        return none;
    }
    return value;
}

/*
 * The bytes of `text`, where a text stands where a byte string is declared, as
 * its UTF-8 bytes (SCE_FORGE.md, "Typing convention"): a C string is the bytes of
 * its UTF-8 up to its terminator, so the view lends the string's own bytes and
 * their count. Whoever writes the view into a byte string's place copies them,
 * as it copies any other view, held to the place's bound
 * (`sce_forge_bounded_bytes`); written to the wire, they cross as a byte string
 * does, so the receiver reads back those bytes and not the text's characters one
 * to a byte.
 */
static inline sce_forge_bytes_view_t sce_forge_text_bytes(const char *text) {
    sce_forge_bytes_view_t view;
    view.data = (const uint8_t *)text;
    view.len = sce_text_length(text);
    return view;
}

/*
 * Text-buffer-build (docs/adr/0184, D3): an algorithm builds the text it returns
 * forward in its caller's destination, `text`, which holds `capacity` bytes and
 * the terminator after them, `*len` of them written so far. Each append is a whole
 * text or one encoded Unicode scalar value, so the destination holds UTF-8, and each
 * is made whole or not at all: one that would pass `capacity` writes nothing and
 * answers false, the buffer's capacity failure. The text is terminated after every
 * append, so the caller reads it as every C text is read, and `*len` is what
 * `len(out)` reads.
 */

/* Whether `code_point` is a Unicode scalar value: no surrogate (U+D800..U+DFFF)
 * and not past U+10FFFF (The Unicode Standard, chapter 3, D76). */
static inline bool sce_forge_algorithm_is_scalar(uint32_t code_point) {
    return code_point < 0xD800u || (code_point > 0xDFFFu && code_point <= 0x10FFFFu);
}

/* The UTF-8 encoding of `code_point` in `bytes`, and how many bytes it is: one
 * to four. A code point that is no scalar value is encoded as U+FFFD, the
 * replacement character: a body that does not declare `may-fail` appends only a
 * code point the build proved a scalar value, so the fallback is never reached,
 * as on every backend. */
static inline size_t sce_forge_algorithm_utf8_encode(uint32_t code_point, char bytes[4]) {
    if (!sce_forge_algorithm_is_scalar(code_point)) {
        code_point = 0xFFFDu;
    }
    if (code_point < 0x80u) {
        bytes[0] = (char)code_point;
        return 1u;
    }
    if (code_point < 0x800u) {
        bytes[0] = (char)(0xC0u | (code_point >> 6));
        bytes[1] = (char)(0x80u | (code_point & 0x3Fu));
        return 2u;
    }
    if (code_point < 0x10000u) {
        bytes[0] = (char)(0xE0u | (code_point >> 12));
        bytes[1] = (char)(0x80u | ((code_point >> 6) & 0x3Fu));
        bytes[2] = (char)(0x80u | (code_point & 0x3Fu));
        return 3u;
    }
    bytes[0] = (char)(0xF0u | (code_point >> 18));
    bytes[1] = (char)(0x80u | ((code_point >> 12) & 0x3Fu));
    bytes[2] = (char)(0x80u | ((code_point >> 6) & 0x3Fu));
    bytes[3] = (char)(0x80u | (code_point & 0x3Fu));
    return 4u;
}

/* The `n` bytes of `bytes` appended to the text, whole, or false and nothing
 * written where they would pass `capacity`. */
static inline bool sce_forge_algorithm_text_append_bytes(char *text, size_t *len, size_t capacity, const char *bytes,
                                                         size_t n) {
    if (n > capacity - *len) {
        return false;
    }
    for (size_t i = 0; i < n; ++i) {
        text[*len + i] = bytes[i];
    }
    *len += n;
    text[*len] = '\0';
    return true;
}

/* The text `src` appended whole, its bytes up to its terminator. */
static inline bool sce_forge_algorithm_text_append(char *text, size_t *len, size_t capacity, const char *src) {
    return sce_forge_algorithm_text_append_bytes(text, len, capacity, src, sce_text_length(src));
}

/* The text `src`, its bytes up to its terminator, written whole over what the
 * destination held, or false with the destination as its caller handed it where
 * `src` holds more than `capacity` bytes. `src` is no part of the destination. */
static inline bool sce_forge_algorithm_text_assign(char *text, size_t *len, size_t capacity, const char *src) {
    const size_t n = sce_text_length(src);
    if (n > capacity) {
        return false;
    }
    *len = 0u;
    return sce_forge_algorithm_text_append_bytes(text, len, capacity, src, n);
}

/* The code point `code_point` appended as its UTF-8 bytes, all of them or none. */
static inline bool sce_forge_algorithm_text_append_code_point(char *text, size_t *len, size_t capacity,
                                                              uint32_t code_point) {
    char bytes[4];
    const size_t n = sce_forge_algorithm_utf8_encode(code_point, bytes);
    return sce_forge_algorithm_text_append_bytes(text, len, capacity, bytes, n);
}

/* The append of a `may-fail` body, which checks the code point: one that is no
 * scalar value records an out-of-range failure in `f` and appends nothing, and
 * an append past `capacity` records the capacity failure. The statement after it
 * returns what was recorded. */
static inline void sce_forge_checked_text_append_code_point(sce_forge_algorithm_failure_t *f, char *text, size_t *len,
                                                            size_t capacity, uint32_t code_point) {
    if (!sce_forge_algorithm_is_scalar(code_point)) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OUT_OF_RANGE);
        return;
    }
    if (!sce_forge_algorithm_text_append_code_point(text, len, capacity, code_point)) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED);
    }
}

/*
 * Every width up to 32 bits computes exactly in `int64_t`, where none of
 * these operations can overflow, and is then held to its own range, with one
 * exception: the product of two `uint32_t` values reaches (2^32 - 1)^2, past
 * INT64_MAX, so it is made in `uint64_t` instead (`sce_forge_checked_mul_u32`
 * below), where it fits; in `int64_t` it would be the very overflow the helper
 * exists to report, and undefined. Division truncates toward zero and `%`
 * takes the dividend's sign, as C99 defines both. A remainder whose quotient
 * overflows has no value either: `MIN % -1` fails as `MIN / -1` does, on
 * every backend.
 */
#define SCE_FORGE_CHECKED_NARROW(SUFFIX, T, LO, HI)                                                                    \
    static inline T sce_forge_checked_fit_##SUFFIX(sce_forge_algorithm_failure_t *f, int64_t v) {                      \
        if (v < (int64_t)(LO) || v > (int64_t)(HI)) {                                                                  \
            sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);                                                 \
            return 0;                                                                                                  \
        }                                                                                                              \
        return (T)v;                                                                                                   \
    }                                                                                                                  \
    static inline T sce_forge_checked_add_##SUFFIX(sce_forge_algorithm_failure_t *f, T a, T b) {                       \
        return sce_forge_checked_fit_##SUFFIX(f, (int64_t)a + (int64_t)b);                                             \
    }                                                                                                                  \
    static inline T sce_forge_checked_sub_##SUFFIX(sce_forge_algorithm_failure_t *f, T a, T b) {                       \
        return sce_forge_checked_fit_##SUFFIX(f, (int64_t)a - (int64_t)b);                                             \
    }                                                                                                                  \
    static inline T sce_forge_checked_div_##SUFFIX(sce_forge_algorithm_failure_t *f, T a, T b) {                       \
        if (b == 0) {                                                                                                  \
            sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_DIVIDE_BY_ZERO);                                           \
            return 0;                                                                                                  \
        }                                                                                                              \
        return sce_forge_checked_fit_##SUFFIX(f, (int64_t)a / (int64_t)b);                                             \
    }                                                                                                                  \
    static inline T sce_forge_checked_rem_##SUFFIX(sce_forge_algorithm_failure_t *f, T a, T b) {                       \
        if (b == 0) {                                                                                                  \
            sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_DIVIDE_BY_ZERO);                                           \
            return 0;                                                                                                  \
        }                                                                                                              \
        (void)sce_forge_checked_fit_##SUFFIX(f, (int64_t)a / (int64_t)b);                                              \
        if (f->failed) {                                                                                               \
            return 0;                                                                                                  \
        }                                                                                                              \
        return (T)((int64_t)a % (int64_t)b);                                                                           \
    }                                                                                                                  \
    static inline T sce_forge_checked_neg_##SUFFIX(sce_forge_algorithm_failure_t *f, T a) {                            \
        return sce_forge_checked_fit_##SUFFIX(f, -(int64_t)a);                                                         \
    }

SCE_FORGE_CHECKED_NARROW(i8, int8_t, INT8_MIN, INT8_MAX)
SCE_FORGE_CHECKED_NARROW(i16, int16_t, INT16_MIN, INT16_MAX)
SCE_FORGE_CHECKED_NARROW(i32, int32_t, INT32_MIN, INT32_MAX)
SCE_FORGE_CHECKED_NARROW(u8, uint8_t, 0, UINT8_MAX)
SCE_FORGE_CHECKED_NARROW(u16, uint16_t, 0, UINT16_MAX)
SCE_FORGE_CHECKED_NARROW(u32, uint32_t, 0, UINT32_MAX)

#undef SCE_FORGE_CHECKED_NARROW

/* The product of two values of a width whose every product `int64_t` holds. */
#define SCE_FORGE_CHECKED_NARROW_MUL(SUFFIX, T)                                                                        \
    static inline T sce_forge_checked_mul_##SUFFIX(sce_forge_algorithm_failure_t *f, T a, T b) {                       \
        return sce_forge_checked_fit_##SUFFIX(f, (int64_t)a * (int64_t)b);                                             \
    }

SCE_FORGE_CHECKED_NARROW_MUL(i8, int8_t)
SCE_FORGE_CHECKED_NARROW_MUL(i16, int16_t)
SCE_FORGE_CHECKED_NARROW_MUL(i32, int32_t)
SCE_FORGE_CHECKED_NARROW_MUL(u8, uint8_t)
SCE_FORGE_CHECKED_NARROW_MUL(u16, uint16_t)

#undef SCE_FORGE_CHECKED_NARROW_MUL

/* (2^32 - 1)^2 passes INT64_MAX and fits UINT64_MAX: made in `uint64_t`. */
static inline uint32_t sce_forge_checked_mul_u32(sce_forge_algorithm_failure_t *f, uint32_t a, uint32_t b) {
    uint64_t product = (uint64_t)a * (uint64_t)b;
    if (product > UINT32_MAX) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return (uint32_t)product;
}

/*
 * 64 bits have no wider type to compute in, so each operation tests its
 * operands against the bounds before it runs (CERT INT32-C / INT30-C).
 */
static inline int64_t sce_forge_checked_add_i64(sce_forge_algorithm_failure_t *f, int64_t a, int64_t b) {
    if ((b > 0 && a > INT64_MAX - b) || (b < 0 && a < INT64_MIN - b)) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return a + b;
}

static inline int64_t sce_forge_checked_sub_i64(sce_forge_algorithm_failure_t *f, int64_t a, int64_t b) {
    if ((b < 0 && a > INT64_MAX + b) || (b > 0 && a < INT64_MIN + b)) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return a - b;
}

static inline int64_t sce_forge_checked_mul_i64(sce_forge_algorithm_failure_t *f, int64_t a, int64_t b) {
    bool overflow;
    if (a == 0 || b == 0) {
        return 0;
    }
    if (a > 0) {
        overflow = b > 0 ? a > INT64_MAX / b : b < INT64_MIN / a;
    } else {
        overflow = b > 0 ? a < INT64_MIN / b : b < INT64_MAX / a;
    }
    if (overflow) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return a * b;
}

static inline int64_t sce_forge_checked_div_i64(sce_forge_algorithm_failure_t *f, int64_t a, int64_t b) {
    if (b == 0) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_DIVIDE_BY_ZERO);
        return 0;
    }
    if (a == INT64_MIN && b == -1) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return a / b;
}

static inline int64_t sce_forge_checked_rem_i64(sce_forge_algorithm_failure_t *f, int64_t a, int64_t b) {
    if (b == 0) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_DIVIDE_BY_ZERO);
        return 0;
    }
    if (a == INT64_MIN && b == -1) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return a % b;
}

static inline int64_t sce_forge_checked_neg_i64(sce_forge_algorithm_failure_t *f, int64_t a) {
    if (a == INT64_MIN) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return -a;
}

static inline uint64_t sce_forge_checked_add_u64(sce_forge_algorithm_failure_t *f, uint64_t a, uint64_t b) {
    if (a > UINT64_MAX - b) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return a + b;
}

static inline uint64_t sce_forge_checked_sub_u64(sce_forge_algorithm_failure_t *f, uint64_t a, uint64_t b) {
    if (b > a) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return a - b;
}

static inline uint64_t sce_forge_checked_mul_u64(sce_forge_algorithm_failure_t *f, uint64_t a, uint64_t b) {
    if (a != 0 && b > UINT64_MAX / a) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return a * b;
}

static inline uint64_t sce_forge_checked_div_u64(sce_forge_algorithm_failure_t *f, uint64_t a, uint64_t b) {
    if (b == 0) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_DIVIDE_BY_ZERO);
        return 0;
    }
    return a / b;
}

static inline uint64_t sce_forge_checked_rem_u64(sce_forge_algorithm_failure_t *f, uint64_t a, uint64_t b) {
    if (b == 0) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_DIVIDE_BY_ZERO);
        return 0;
    }
    return a % b;
}

static inline uint64_t sce_forge_checked_neg_u64(sce_forge_algorithm_failure_t *f, uint64_t a) {
    if (a != 0) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return a;
}

/*
 * The wrapping and saturating families (docs/adr/0063, section 1). For a type
 * T of width W that holds [m, M], and e the exact integer result of `add`,
 * `sub`, `mul` or `neg`:
 *
 *   wrapping    the r in [m, M] with r = e (mod 2^W): two's complement for a
 *               signed T;
 *   saturating  max(m, min(M, e)).
 *
 * Both have a value on every input, so neither takes a failure record, and
 * neither executes an operation C leaves undefined or implementation-defined
 * on any input. A saturating negation of an unsigned value would be 0 for
 * every input, and is not a helper: the generator refuses it where it is
 * written.
 */

/*
 * An unsigned wrapping operation is computed in WIDE, which is `unsigned int`
 * for 8 and 16 bits, `unsigned long` for 32 and `unsigned long long` for 64.
 * Each holds every value of its width (C11 5.2.4.2.1) and has a rank no lower
 * than `unsigned int`'s, so it is never promoted to `int`: a `uint16_t`
 * product such as 65535 * 65535 would overflow `int` (C11 6.3.1.1, 6.5p5).
 * WIDE's arithmetic is reduced modulo a power of two no smaller than 2^W, and
 * the conversion back to T reduces it modulo 2^W (C11 6.3.1.3p2), which is
 * the definition.
 */
#define SCE_FORGE_WRAPPING_UNSIGNED(SUFFIX, T, WIDE)                                                                   \
    static inline T sce_forge_wrapping_add_##SUFFIX(T a, T b) {                                                        \
        return (T)((WIDE)a + (WIDE)b);                                                                                 \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_sub_##SUFFIX(T a, T b) {                                                        \
        return (T)((WIDE)a - (WIDE)b);                                                                                 \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_mul_##SUFFIX(T a, T b) {                                                        \
        return (T)((WIDE)a * (WIDE)b);                                                                                 \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_neg_##SUFFIX(T a) {                                                             \
        return (T)((WIDE)0 - (WIDE)a);                                                                                 \
    }

SCE_FORGE_WRAPPING_UNSIGNED(u8, uint8_t, unsigned int)
SCE_FORGE_WRAPPING_UNSIGNED(u16, uint16_t, unsigned int)
SCE_FORGE_WRAPPING_UNSIGNED(u32, uint32_t, unsigned long)
SCE_FORGE_WRAPPING_UNSIGNED(u64, uint64_t, unsigned long long)

#undef SCE_FORGE_WRAPPING_UNSIGNED

/*
 * A signed type and the unsigned type of its width are one ring with two sets
 * of representatives, so a signed wrapping operation is the unsigned one on
 * its operands' two's-complement patterns. A conversion to an unsigned type is
 * defined modulo 2^W for every value (C11 6.3.1.3p2), which gives the pattern.
 * The way back is the branch in `from_bits`, because converting a pattern
 * above M to the signed type is implementation-defined (C11 6.3.1.3p3): a
 * pattern p above M stands for p - 2^W, which is -(UMAX - p) - 1, and every
 * step of that is in range.
 */
#define SCE_FORGE_WRAPPING_SIGNED(SUFFIX, T, USUFFIX, UT, HI, UHI)                                                     \
    static inline T sce_forge_wrapping_from_bits_##SUFFIX(UT bits) {                                                   \
        if (bits <= (UT)(HI)) {                                                                                        \
            return (T)bits;                                                                                            \
        }                                                                                                              \
        return (T)(-(T)((UT)(UHI) - bits) - 1);                                                                        \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_add_##SUFFIX(T a, T b) {                                                        \
        return sce_forge_wrapping_from_bits_##SUFFIX(sce_forge_wrapping_add_##USUFFIX((UT)a, (UT)b));                  \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_sub_##SUFFIX(T a, T b) {                                                        \
        return sce_forge_wrapping_from_bits_##SUFFIX(sce_forge_wrapping_sub_##USUFFIX((UT)a, (UT)b));                  \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_mul_##SUFFIX(T a, T b) {                                                        \
        return sce_forge_wrapping_from_bits_##SUFFIX(sce_forge_wrapping_mul_##USUFFIX((UT)a, (UT)b));                  \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_neg_##SUFFIX(T a) {                                                             \
        return sce_forge_wrapping_from_bits_##SUFFIX(sce_forge_wrapping_neg_##USUFFIX((UT)a));                         \
    }

SCE_FORGE_WRAPPING_SIGNED(i8, int8_t, u8, uint8_t, INT8_MAX, UINT8_MAX)
SCE_FORGE_WRAPPING_SIGNED(i16, int16_t, u16, uint16_t, INT16_MAX, UINT16_MAX)
SCE_FORGE_WRAPPING_SIGNED(i32, int32_t, u32, uint32_t, INT32_MAX, UINT32_MAX)
SCE_FORGE_WRAPPING_SIGNED(i64, int64_t, u64, uint64_t, INT64_MAX, UINT64_MAX)

#undef SCE_FORGE_WRAPPING_SIGNED

/*
 * A shift (SCE_FORGE.md §3.4.1, "The width of a shift"): for a type T of width
 * W and a count n at least 0, the exact result reduced to W, which has a value
 * on every such count:
 *
 *   shl   a * 2^n reduced to W, so 0 from n = W;
 *   shr   the floor of a / 2^n, so 0 from n = W, or -1 for a negative a;
 *   ushr  the floor of u / 2^n, u the W-bit unsigned pattern of a.
 *
 * C's own operators leave a count at or past the width undefined, a left shift
 * of a negative value undefined, and a right shift of one
 * implementation-defined (C11 6.5.7), so none of the three is reached by them:
 * the count is tested against the width first, a left shift is made in the
 * unsigned type of the width, never promoted to `int` (WIDE as for the
 * wrapping family), and a negative value is shifted right as the complement
 * of a non-negative one, -1 - ((-1 - a) >> n), whose every step is in range.
 * The count arrives as `uint64_t`, which holds every count of every type the
 * generator converts to it. A count below 0 has no exact result: the checked
 * family below records it as out of range.
 */
#define SCE_FORGE_WRAPPING_SHIFT_UNSIGNED(SUFFIX, T, WIDE, BITS)                                                       \
    static inline T sce_forge_wrapping_shl_##SUFFIX(T a, uint64_t n) {                                                 \
        if (n >= (uint64_t)(BITS)) {                                                                                   \
            return (T)0;                                                                                               \
        }                                                                                                              \
        return (T)((WIDE)a << n);                                                                                      \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_shr_##SUFFIX(T a, uint64_t n) {                                                 \
        if (n >= (uint64_t)(BITS)) {                                                                                   \
            return (T)0;                                                                                               \
        }                                                                                                              \
        return (T)((WIDE)a >> n);                                                                                      \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_ushr_##SUFFIX(T a, uint64_t n) {                                                \
        return sce_forge_wrapping_shr_##SUFFIX(a, n);                                                                  \
    }

SCE_FORGE_WRAPPING_SHIFT_UNSIGNED(u8, uint8_t, unsigned int, 8)
SCE_FORGE_WRAPPING_SHIFT_UNSIGNED(u16, uint16_t, unsigned int, 16)
SCE_FORGE_WRAPPING_SHIFT_UNSIGNED(u32, uint32_t, unsigned long, 32)
SCE_FORGE_WRAPPING_SHIFT_UNSIGNED(u64, uint64_t, unsigned long long, 64)

#undef SCE_FORGE_WRAPPING_SHIFT_UNSIGNED

#define SCE_FORGE_WRAPPING_SHIFT_SIGNED(SUFFIX, T, USUFFIX, UT, BITS)                                                  \
    static inline T sce_forge_wrapping_shl_##SUFFIX(T a, uint64_t n) {                                                 \
        return sce_forge_wrapping_from_bits_##SUFFIX(sce_forge_wrapping_shl_##USUFFIX((UT)a, n));                      \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_shr_##SUFFIX(T a, uint64_t n) {                                                 \
        uint64_t places = n >= (uint64_t)(BITS) ? (uint64_t)(BITS) - 1u : n;                                           \
        if (a >= 0) {                                                                                                  \
            return (T)(a >> places);                                                                                   \
        }                                                                                                              \
        return (T)(-1 - ((-1 - a) >> places));                                                                         \
    }                                                                                                                  \
    static inline T sce_forge_wrapping_ushr_##SUFFIX(T a, uint64_t n) {                                                \
        return sce_forge_wrapping_from_bits_##SUFFIX(sce_forge_wrapping_shr_##USUFFIX((UT)a, n));                      \
    }

SCE_FORGE_WRAPPING_SHIFT_SIGNED(i8, int8_t, u8, uint8_t, 8)
SCE_FORGE_WRAPPING_SHIFT_SIGNED(i16, int16_t, u16, uint16_t, 16)
SCE_FORGE_WRAPPING_SHIFT_SIGNED(i32, int32_t, u32, uint32_t, 32)
SCE_FORGE_WRAPPING_SHIFT_SIGNED(i64, int64_t, u64, uint64_t, 64)

#undef SCE_FORGE_WRAPPING_SHIFT_SIGNED

/*
 * The checked shifts of a `may-fail` body: a count below 0 recorded as out of
 * range, and 0 yielded; every other count the shift above. The count arrives as
 * `int64_t`, which holds every count that may be below 0 the generator checks.
 */
#define SCE_FORGE_CHECKED_SHIFT(SUFFIX, T)                                                                             \
    static inline T sce_forge_checked_shl_##SUFFIX(sce_forge_algorithm_failure_t *f, T a, int64_t n) {                 \
        if (n < 0) {                                                                                                   \
            sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OUT_OF_RANGE);                                             \
            return 0;                                                                                                  \
        }                                                                                                              \
        return sce_forge_wrapping_shl_##SUFFIX(a, (uint64_t)n);                                                        \
    }                                                                                                                  \
    static inline T sce_forge_checked_shr_##SUFFIX(sce_forge_algorithm_failure_t *f, T a, int64_t n) {                 \
        if (n < 0) {                                                                                                   \
            sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OUT_OF_RANGE);                                             \
            return 0;                                                                                                  \
        }                                                                                                              \
        return sce_forge_wrapping_shr_##SUFFIX(a, (uint64_t)n);                                                        \
    }                                                                                                                  \
    static inline T sce_forge_checked_ushr_##SUFFIX(sce_forge_algorithm_failure_t *f, T a, int64_t n) {                \
        if (n < 0) {                                                                                                   \
            sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OUT_OF_RANGE);                                             \
            return 0;                                                                                                  \
        }                                                                                                              \
        return sce_forge_wrapping_ushr_##SUFFIX(a, (uint64_t)n);                                                       \
    }

SCE_FORGE_CHECKED_SHIFT(i8, int8_t)
SCE_FORGE_CHECKED_SHIFT(i16, int16_t)
SCE_FORGE_CHECKED_SHIFT(i32, int32_t)
SCE_FORGE_CHECKED_SHIFT(i64, int64_t)
SCE_FORGE_CHECKED_SHIFT(u8, uint8_t)
SCE_FORGE_CHECKED_SHIFT(u16, uint16_t)
SCE_FORGE_CHECKED_SHIFT(u32, uint32_t)
SCE_FORGE_CHECKED_SHIFT(u64, uint64_t)

#undef SCE_FORGE_CHECKED_SHIFT

/*
 * An unsigned saturating operation is the wrapping one where nothing wraps,
 * and M or 0 where it would. A sum wraps exactly when it comes out below an
 * operand, a difference when the subtrahend is the larger, and a product when
 * one operand exceeds M divided by the other (Hacker's Delight, section 2-13).
 * No test needs a wider type, so one shape serves every width, 64 bits
 * included.
 */
#define SCE_FORGE_SATURATING_UNSIGNED(SUFFIX, T, HI)                                                                   \
    static inline T sce_forge_saturating_add_##SUFFIX(T a, T b) {                                                      \
        T sum = sce_forge_wrapping_add_##SUFFIX(a, b);                                                                 \
        if (sum < a) {                                                                                                 \
            return (T)(HI);                                                                                            \
        }                                                                                                              \
        return sum;                                                                                                    \
    }                                                                                                                  \
    static inline T sce_forge_saturating_sub_##SUFFIX(T a, T b) {                                                      \
        if (b > a) {                                                                                                   \
            return (T)0;                                                                                               \
        }                                                                                                              \
        return sce_forge_wrapping_sub_##SUFFIX(a, b);                                                                  \
    }                                                                                                                  \
    static inline T sce_forge_saturating_mul_##SUFFIX(T a, T b) {                                                      \
        if (a != 0 && b > (T)(HI) / a) {                                                                               \
            return (T)(HI);                                                                                            \
        }                                                                                                              \
        return sce_forge_wrapping_mul_##SUFFIX(a, b);                                                                  \
    }

SCE_FORGE_SATURATING_UNSIGNED(u8, uint8_t, UINT8_MAX)
SCE_FORGE_SATURATING_UNSIGNED(u16, uint16_t, UINT16_MAX)
SCE_FORGE_SATURATING_UNSIGNED(u32, uint32_t, UINT32_MAX)
SCE_FORGE_SATURATING_UNSIGNED(u64, uint64_t, UINT64_MAX)

#undef SCE_FORGE_SATURATING_UNSIGNED

/*
 * A signed saturating operation tests its operands against the bounds before
 * it runs, as the 64-bit checked helpers do (CERT INT32-C), and answers the
 * bound the exact result passed instead of failing: no wider type is needed,
 * so one shape serves every width, 64 bits included. Each bound expression is
 * in range on the branch that evaluates it, a division by an operand is made
 * only where the operand is not 0, and no division is `MIN / -1`. A product
 * past a bound has the sign of the operands' product, which says which bound.
 */
#define SCE_FORGE_SATURATING_SIGNED(SUFFIX, T, LO, HI)                                                                 \
    static inline T sce_forge_saturating_add_##SUFFIX(T a, T b) {                                                      \
        if (b > 0 && a > (HI) - b) {                                                                                   \
            return (T)(HI);                                                                                            \
        }                                                                                                              \
        if (b < 0 && a < (LO) - b) {                                                                                   \
            return (T)(LO);                                                                                            \
        }                                                                                                              \
        return (T)(a + b);                                                                                             \
    }                                                                                                                  \
    static inline T sce_forge_saturating_sub_##SUFFIX(T a, T b) {                                                      \
        if (b < 0 && a > (HI) + b) {                                                                                   \
            return (T)(HI);                                                                                            \
        }                                                                                                              \
        if (b > 0 && a < (LO) + b) {                                                                                   \
            return (T)(LO);                                                                                            \
        }                                                                                                              \
        return (T)(a - b);                                                                                             \
    }                                                                                                                  \
    static inline T sce_forge_saturating_mul_##SUFFIX(T a, T b) {                                                      \
        bool past;                                                                                                     \
        if (a == 0 || b == 0) {                                                                                        \
            return (T)0;                                                                                               \
        }                                                                                                              \
        if (a > 0) {                                                                                                   \
            past = b > 0 ? a > (HI) / b : b < (LO) / a;                                                                \
        } else {                                                                                                       \
            past = b > 0 ? a < (LO) / b : b < (HI) / a;                                                                \
        }                                                                                                              \
        if (past && (a > 0) == (b > 0)) {                                                                              \
            return (T)(HI);                                                                                            \
        }                                                                                                              \
        if (past) {                                                                                                    \
            return (T)(LO);                                                                                            \
        }                                                                                                              \
        return (T)(a * b);                                                                                             \
    }                                                                                                                  \
    static inline T sce_forge_saturating_neg_##SUFFIX(T a) {                                                           \
        if (a == (LO)) {                                                                                               \
            return (T)(HI);                                                                                            \
        }                                                                                                              \
        return (T)(-a);                                                                                                \
    }

SCE_FORGE_SATURATING_SIGNED(i8, int8_t, INT8_MIN, INT8_MAX)
SCE_FORGE_SATURATING_SIGNED(i16, int16_t, INT16_MIN, INT16_MAX)
SCE_FORGE_SATURATING_SIGNED(i32, int32_t, INT32_MIN, INT32_MAX)
SCE_FORGE_SATURATING_SIGNED(i64, int64_t, INT64_MIN, INT64_MAX)

#undef SCE_FORGE_SATURATING_SIGNED

/*
 * The lattice family (SCE_FORGE.md §3.4.2): the greater and the lesser of two
 * values of one type, which is always one of them, so it never leaves the type
 * and needs no rule. A function rather than a macro, so a call evaluates each
 * operand once, where `((a) < (b) ? (b) : (a))` would evaluate the one it
 * chooses twice. Both operands are of the helper's type, so the comparison
 * never crosses a signedness; a narrow operand is promoted to `int` for it,
 * which holds every value of the type, and the result is the operand itself.
 */
#define SCE_FORGE_LATTICE(SUFFIX, T)                                                                                   \
    static inline T sce_forge_lattice_max_##SUFFIX(T a, T b) {                                                         \
        return (T)(a < b ? b : a);                                                                                     \
    }                                                                                                                  \
    static inline T sce_forge_lattice_min_##SUFFIX(T a, T b) {                                                         \
        return (T)(b < a ? b : a);                                                                                     \
    }

SCE_FORGE_LATTICE(u8, uint8_t)
SCE_FORGE_LATTICE(u16, uint16_t)
SCE_FORGE_LATTICE(u32, uint32_t)
SCE_FORGE_LATTICE(u64, uint64_t)
SCE_FORGE_LATTICE(i8, int8_t)
SCE_FORGE_LATTICE(i16, int16_t)
SCE_FORGE_LATTICE(i32, int32_t)
SCE_FORGE_LATTICE(i64, int64_t)

#undef SCE_FORGE_LATTICE

/*
 * A value stored where a narrower integer type is declared: the same value,
 * or 0 and an overflow when the type cannot hold it — never a wrapped one.
 * The value arrives as `int64_t` (from a signed type) or `uint64_t` (from an
 * unsigned one), either of which holds it exactly, so one helper per target
 * and signedness serves every source width. A pair whose every value fits
 * (`i64` from signed, `u64` from unsigned) has no helper: the generator
 * emits no check there.
 */
#define SCE_FORGE_CHECKED_INTO(SUFFIX, T, LO, HI)                                                                      \
    static inline T sce_forge_checked_narrow_##SUFFIX##_from_i(sce_forge_algorithm_failure_t *f, int64_t v) {          \
        if (v < (int64_t)(LO) || v > (int64_t)(HI)) {                                                                  \
            sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);                                                 \
            return 0;                                                                                                  \
        }                                                                                                              \
        return (T)v;                                                                                                   \
    }                                                                                                                  \
    static inline T sce_forge_checked_narrow_##SUFFIX##_from_u(sce_forge_algorithm_failure_t *f, uint64_t v) {         \
        if (v > (uint64_t)(HI)) {                                                                                      \
            sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);                                                 \
            return 0;                                                                                                  \
        }                                                                                                              \
        return (T)v;                                                                                                   \
    }

SCE_FORGE_CHECKED_INTO(i8, int8_t, INT8_MIN, INT8_MAX)
SCE_FORGE_CHECKED_INTO(i16, int16_t, INT16_MIN, INT16_MAX)
SCE_FORGE_CHECKED_INTO(i32, int32_t, INT32_MIN, INT32_MAX)
SCE_FORGE_CHECKED_INTO(u8, uint8_t, 0, UINT8_MAX)
SCE_FORGE_CHECKED_INTO(u16, uint16_t, 0, UINT16_MAX)
SCE_FORGE_CHECKED_INTO(u32, uint32_t, 0, UINT32_MAX)

#undef SCE_FORGE_CHECKED_INTO

/*
 * Whether index `i` is inside a collection of `len` elements; an out-of-range
 * failure recorded when it is not. The read is written after it
 * (`inside ? xs[i] : 0`), so an index outside is never read — an empty
 * collection included. The index arrives as `int64_t` (from a signed type)
 * or `uint64_t` (from an unsigned one), either of which holds it exactly.
 */
static inline bool sce_forge_checked_index_from_i(sce_forge_algorithm_failure_t *f, int64_t i, size_t len) {
    if (i < 0 || (uint64_t)i >= (uint64_t)len) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OUT_OF_RANGE);
        return false;
    }
    return true;
}

static inline bool sce_forge_checked_index_from_u(sce_forge_algorithm_failure_t *f, uint64_t i, size_t len) {
    if (i >= (uint64_t)len) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OUT_OF_RANGE);
        return false;
    }
    return true;
}

/*
 * The same test of an index of a collection held in an array of `capacity`
 * places, whose length `len` never passes it: the index is tested against
 * the lesser of the two, which is `len`, so the answer is the one above. The
 * capacity is tested so that a compiler, which knows the array's extent and
 * not that the length stays within it, sees every index the read after the
 * test takes inside the array (`inside ? xs.data[i] : 0`), a constant index
 * past its end included (`-Warray-bounds`).
 */
static inline bool sce_forge_checked_held_index_from_i(sce_forge_algorithm_failure_t *f, int64_t i, size_t len,
                                                       size_t capacity) {
    return sce_forge_checked_index_from_i(f, i, len < capacity ? len : capacity);
}

static inline bool sce_forge_checked_held_index_from_u(sce_forge_algorithm_failure_t *f, uint64_t i, size_t len,
                                                       size_t capacity) {
    return sce_forge_checked_index_from_u(f, i, len < capacity ? len : capacity);
}

static inline int64_t sce_forge_checked_narrow_i64_from_u(sce_forge_algorithm_failure_t *f, uint64_t v) {
    if (v > (uint64_t)INT64_MAX) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return (int64_t)v;
}

static inline uint64_t sce_forge_checked_narrow_u64_from_i(sce_forge_algorithm_failure_t *f, int64_t v) {
    if (v < 0) {
        sce_forge_algorithm_fail(f, SCE_FORGE_ALGORITHM_OVERFLOW);
        return 0;
    }
    return (uint64_t)v;
}

/*
 * A real made an integer by the expression language's `round(x)` and
 * `floor(x)` (SCE_FORGE.md §3.4.1): `round` half away from zero, as C99's
 * `llround` and every other backend round, and `floor` toward negative
 * infinity. Written here and not taken from `<math.h>`, which is not a
 * freestanding header: a machine's core, and every forge kind it calls, links no
 * mathematics library (docs/adr/0110, D1).
 *
 * From 2^52 on, every double is a whole number, so its conversion is exact.
 * Below it, the conversion toward zero is exact and so is the fraction `x - t`,
 * which is less than one in magnitude and lies on the grid of `x`'s last digit;
 * one comparison of it decides the step. For every value an `int64_t` holds the
 * answer is C99's. Where C99 leaves the answer unspecified and a conversion
 * would be undefined (NaN, an infinity, a value past `int64_t`), the answer is a
 * saturating conversion's: NaN is 0, and a value past either end is that end.
 */
#define SCE_FORGE_REAL_WHOLE_FROM 4503599627370496.0   /* 2^52 */
#define SCE_FORGE_REAL_INT64_END 9223372036854775808.0 /* 2^63 */

/* Whether `x` needs no rounding, and then its integer in `*whole`. No
 * comparison holds for NaN, so it reaches the last branch. */
static inline bool sce_forge_real_whole_already(double x, int64_t *whole) {
    if (x > -SCE_FORGE_REAL_WHOLE_FROM && x < SCE_FORGE_REAL_WHOLE_FROM) {
        return false;
    }
    if (x >= SCE_FORGE_REAL_INT64_END) {
        *whole = INT64_MAX;
    } else if (x < -SCE_FORGE_REAL_INT64_END) {
        *whole = INT64_MIN;
    } else if (x >= SCE_FORGE_REAL_WHOLE_FROM || x <= -SCE_FORGE_REAL_WHOLE_FROM) {
        *whole = (int64_t)x;
    } else {
        *whole = 0;
    }
    return true;
}

static inline int64_t sce_forge_real_floor(double x) {
    int64_t whole;
    if (sce_forge_real_whole_already(x, &whole)) {
        return whole;
    }
    const int64_t t = (int64_t)x;
    return (double)t > x ? t - 1 : t;
}

static inline int64_t sce_forge_real_round(double x) {
    int64_t whole;
    if (sce_forge_real_whole_already(x, &whole)) {
        return whole;
    }
    const int64_t t = (int64_t)x;
    const double fraction = x - (double)t;
    if (fraction >= 0.5) {
        return t + 1;
    }
    if (fraction <= -0.5) {
        return t - 1;
    }
    return t;
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_C_FORGE_ALGORITHM_H */
