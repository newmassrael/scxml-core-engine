/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * How each `sce:type` is written into a saved state and read back on the C11
 * backend: only if it is one, since a value of another kind, or one its width
 * cannot hold, is refused rather than converted. The functions a generated
 * machine's `_save` and `_restore` call, one per type, named as the type is.
 *
 * A value is written as the JSON value model holds it (a number's text, a
 * string, a bool, an array, an object, null) and read back from a span of a
 * judged text (`sce/saved_json.h`), a refusal naming what holds a value that is
 * not the type's. A 64-bit integer is a text, since a reader that holds JSON
 * numbers as doubles would lose its low bits and a saved state outlives the
 * backend that wrote it.
 *
 * Header-only, allocation-free. Cross-language siblings:
 * sce/include/saved/SavedValues.h (C++), backends/go/runtime/saved_values.go,
 * backends/python/runtime/sce_runtime/saved_values.py, com.sce.runtime.SavedValues
 * (Kotlin) and the `SavedValue` trait of sce_rust_runtime::saved_state (Rust).
 */
#ifndef SCE_SAVED_VALUES_H
#define SCE_SAVED_VALUES_H

#include "sce/iregexp.h"
#include "sce/number_text.h"
#include "sce/saved_json.h"
#include "sce/session_id.h"

#include <limits.h>
#include <math.h>
#include <stdint.h>
#include <stdlib.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ── Write: a value's saved form ──────────────────────────────────────────── */

static inline void sce_saved_write_uint8(sce_jw_t *w, uint8_t v) {
    sce_jw_uint(w, v);
}

static inline void sce_saved_write_uint16(sce_jw_t *w, uint16_t v) {
    sce_jw_uint(w, v);
}

static inline void sce_saved_write_uint32(sce_jw_t *w, uint32_t v) {
    sce_jw_uint(w, v);
}

static inline void sce_saved_write_int8(sce_jw_t *w, int8_t v) {
    sce_jw_int(w, v);
}

static inline void sce_saved_write_int16(sce_jw_t *w, int16_t v) {
    sce_jw_int(w, v);
}

static inline void sce_saved_write_int32(sce_jw_t *w, int32_t v) {
    sce_jw_int(w, v);
}

/* A 64-bit integer is written as a text. */
static inline void sce_saved_write_uint64(sce_jw_t *w, uint64_t v) {
    char text[24];
    const int n = snprintf(text, sizeof(text), "%llu", (unsigned long long)v);
    sce_jw_string_n(w, text, n > 0 ? (size_t)n : 0u);
}

static inline void sce_saved_write_int64(sce_jw_t *w, int64_t v) {
    char text[24];
    const int n = snprintf(text, sizeof(text), "%lld", (long long)v);
    sce_jw_string_n(w, text, n > 0 ? (size_t)n : 0u);
}

/* A real's saved form: the one number text every engine writes (ARCHITECTURE.md,
 * "JSON Number Text"), and, for a value that is not finite, which JSON has no
 * spelling for, the text every backend reads it back from. */
static inline void sce_saved_write_float64(sce_jw_t *w, double v) {
    char text[64];
    if (v != v) {
        sce_jw_string(w, "NaN");
    } else if (v - v != 0.0) {
        sce_jw_string(w, v > 0.0 ? "Infinity" : "-Infinity");
    } else {
        const size_t n = sce_number_text(v, text, sizeof(text));
        sce_jw_number_text(w, text, n);
    }
}

/* A 32-bit real's saved form: that of the 64-bit real it widens to, which is exact. */
static inline void sce_saved_write_float32(sce_jw_t *w, float v) {
    sce_saved_write_float64(w, (double)v);
}

static inline void sce_saved_write_bool(sce_jw_t *w, bool v) {
    sce_jw_bool(w, v);
}

static inline void sce_saved_write_string(sce_jw_t *w, const char *v) {
    sce_jw_string(w, v);
}

/* A byte string's byte-exact Latin-1 text, each byte the character of that code
 * point (docs/adr/0005, decision 2): the spelling it takes on the wire, so one
 * value is one text on every backend. The text is UTF-8, as every string is, so
 * a byte past 0x7F is its two-byte form. */
static inline void sce_saved_write_bytes(sce_jw_t *w, const uint8_t *v, size_t n) {
    sce_jw_put_(w, "\"", 1u);
    for (size_t i = 0u; i < n; ++i) {
        if (v[i] < 0x80u) {
            const char one = (char)v[i];
            sce_jw_escaped_(w, &one, 1u);
        } else {
            char two[2];
            two[0] = (char)(0xC0u | (v[i] >> 6));
            two[1] = (char)(0x80u | (v[i] & 0x3Fu));
            sce_jw_put_(w, two, 2u);
        }
    }
    sce_jw_put_(w, "\"", 1u);
}

/* ── Read: a value back from its saved form ───────────────────────────────── */

/* The refusal of `v`, saved for `what`, which is not `kind` (`a number`, `a
 * text`, ...). A null is named apart: it is an absent value (docs/adr/0055),
 * which only a place the restoring build declares optional reads, so a state
 * saved after a widening is refused at its first null by a build from before it. */
static inline bool sce_saved_not_a_(sce_jv_t v, const char *what, const char *kind, sce_saved_error_t *err) {
    if (sce_jv_is_null(v)) {
        return sce_saved_refuse(err, "'%s' is absent (null), and its type is not optional", what);
    }
    return sce_saved_refuse(err, "'%s' is not %s", what, kind);
}

/* `text` (`n` bytes) as an optional minus and then digits, nothing else, and the
 * signed 64-bit whole number it spells when that fits. */
static inline bool sce_saved_parse_int64_(const char *text, size_t n, int64_t *out) {
    const size_t at = (n > 0u && text[0] == '-') ? 1u : 0u;
    if (at >= n) {
        return false;
    }
    uint64_t magnitude = 0u;
    for (size_t i = at; i < n; ++i) {
        if (text[i] < '0' || text[i] > '9') {
            return false;
        }
        const uint64_t digit = (uint64_t)(text[i] - '0');
        if (magnitude > (UINT64_MAX - digit) / 10u) {
            return false;
        }
        magnitude = magnitude * 10u + digit;
    }
    if (at == 1u) {
        if (magnitude > (uint64_t)INT64_MAX + 1u) {
            return false;
        }
        *out = magnitude == (uint64_t)INT64_MAX + 1u ? INT64_MIN : -(int64_t)magnitude;
    } else {
        if (magnitude > (uint64_t)INT64_MAX) {
            return false;
        }
        *out = (int64_t)magnitude;
    }
    return true;
}

static inline bool sce_saved_parse_uint64_(const char *text, size_t n, uint64_t *out) {
    uint64_t magnitude = 0u;
    if (n == 0u) {
        return false;
    }
    for (size_t i = 0u; i < n; ++i) {
        if (text[i] < '0' || text[i] > '9') {
            return false;
        }
        const uint64_t digit = (uint64_t)(text[i] - '0');
        if (magnitude > (UINT64_MAX - digit) / 10u) {
            return false;
        }
        magnitude = magnitude * 10u + digit;
    }
    *out = magnitude;
    return true;
}

/* A number of at least `least` and at most `most`, written as a whole. */
static inline bool sce_saved_whole_(sce_jv_t v, const char *what, int64_t least, int64_t most, int64_t *out,
                                    sce_saved_error_t *err) {
    int64_t n = 0;
    if (sce_jv_kind(v) != SCE_JSON_NUMBER) {
        return sce_saved_not_a_(v, what, "a number", err);
    }
    if (!sce_saved_parse_int64_(v.p, sce_jv_number_len(v), &n) || n < least || n > most) {
        return sce_saved_refuse(err, "'%s' (%.*s) is not a whole number its type can hold", what,
                                (int)sce_jv_number_len(v), v.p);
    }
    *out = n;
    return true;
}

#define SCE_SAVED_READ_WHOLE_(suffix, type, least, most)                                                               \
    static inline bool sce_saved_read_##suffix(sce_jv_t v, const char *what, type *out, sce_saved_error_t *err) {      \
        int64_t n = 0;                                                                                                 \
        if (!sce_saved_whole_(v, what, (least), (most), &n, err)) {                                                    \
            return false;                                                                                              \
        }                                                                                                              \
        *out = (type)n;                                                                                                \
        return true;                                                                                                   \
    }

SCE_SAVED_READ_WHOLE_(uint8, uint8_t, 0, 0xFF)
SCE_SAVED_READ_WHOLE_(uint16, uint16_t, 0, 0xFFFF)
SCE_SAVED_READ_WHOLE_(uint32, uint32_t, 0, 0xFFFFFFFFLL)
SCE_SAVED_READ_WHOLE_(int8, int8_t, -128, 127)
SCE_SAVED_READ_WHOLE_(int16, int16_t, -32768, 32767)
SCE_SAVED_READ_WHOLE_(int32, int32_t, INT32_MIN, INT32_MAX)

#undef SCE_SAVED_READ_WHOLE_

/* A 64-bit whole number, written as a text, read into `text`. */
static inline bool sce_saved_wide_text_(sce_jv_t v, const char *what, char *text, size_t cap, size_t *len,
                                        sce_saved_error_t *err) {
    if (sce_jv_kind(v) != SCE_JSON_STRING) {
        return sce_saved_not_a_(v, what, "a 64-bit whole number written as a text", err);
    }
    if (!sce_jv_string(v, text, cap, len)) {
        return sce_saved_refuse(err, "'%s' (%s) is not a whole number its type can hold", what, text);
    }
    return true;
}

static inline bool sce_saved_read_uint64(sce_jv_t v, const char *what, uint64_t *out, sce_saved_error_t *err) {
    char text[40];
    size_t n = 0u;
    if (!sce_saved_wide_text_(v, what, text, sizeof(text), &n, err)) {
        return false;
    }
    if (!sce_saved_parse_uint64_(text, n, out)) {
        return sce_saved_refuse(err, "'%s' (%s) is not a whole number its type can hold", what, text);
    }
    return true;
}

static inline bool sce_saved_read_int64(sce_jv_t v, const char *what, int64_t *out, sce_saved_error_t *err) {
    char text[40];
    size_t n = 0u;
    if (!sce_saved_wide_text_(v, what, text, sizeof(text), &n, err)) {
        return false;
    }
    if (!sce_saved_parse_int64_(text, n, out)) {
        return sce_saved_refuse(err, "'%s' (%s) is not a whole number its type can hold", what, text);
    }
    return true;
}

/* A real: a number, or the text a value JSON cannot spell is written as. A number
 * past the range of a 64-bit real reads as the infinity it rounds to, as every
 * other backend reads it; only a text that is no number is refused. */
static inline bool sce_saved_read_float64(sce_jv_t v, const char *what, double *out, sce_saved_error_t *err) {
    char text[64];
    char *stop = NULL;
    size_t n = 0u;
    double real = 0.0;
    if (sce_jv_kind(v) == SCE_JSON_STRING) {
        if (sce_jv_string_is(v, "NaN")) {
            *out = (double)NAN;
            return true;
        }
        if (sce_jv_string_is(v, "Infinity")) {
            *out = (double)INFINITY;
            return true;
        }
        if (sce_jv_string_is(v, "-Infinity")) {
            *out = -(double)INFINITY;
            return true;
        }
    }
    if (sce_jv_kind(v) != SCE_JSON_NUMBER) {
        return sce_saved_not_a_(v, what, "a number", err);
    }
    n = sce_jv_number_len(v);
    if (n >= sizeof(text)) {
        /* Longer than any real's shortest spelling, but a number all the same. */
        n = sizeof(text) - 1u;
    }
    memcpy(text, v.p, n);
    text[n] = '\0';
    real = strtod(text, &stop);
    if (stop != text + n) {
        return sce_saved_refuse(err, "'%s' (%s) is not a number", what, text);
    }
    *out = real;
    return true;
}

static inline bool sce_saved_read_float32(sce_jv_t v, const char *what, float *out, sce_saved_error_t *err) {
    double real = 0.0;
    if (!sce_saved_read_float64(v, what, &real, err)) {
        return false;
    }
    *out = (float)real;
    return true;
}

static inline bool sce_saved_read_bool(sce_jv_t v, const char *what, bool *out, sce_saved_error_t *err) {
    if (sce_jv_kind(v) != SCE_JSON_BOOL) {
        return sce_saved_not_a_(v, what, "a truth value", err);
    }
    *out = sce_jv_as_bool(v);
    return true;
}

/* A text read back only if it holds no more than the `capacity` UTF-8 bytes the
 * machine bounds it by: a machine never holds more, and a restored one must not
 * be the first to. `out` has room for `capacity` bytes and a terminator. */
static inline bool sce_saved_read_string_bounded(sce_jv_t v, const char *what, char *out, size_t capacity,
                                                 sce_saved_error_t *err) {
    size_t held = 0u;
    if (sce_jv_kind(v) != SCE_JSON_STRING) {
        return sce_saved_not_a_(v, what, "a text", err);
    }
    held = sce_jv_string_len(v);
    if (held > capacity) {
        return sce_saved_refuse(err, "'%s' holds %lu UTF-8 bytes, past the %lu it is bounded by", what,
                                (unsigned long)held, (unsigned long)capacity);
    }
    return sce_jv_string(v, out, capacity + 1u, NULL);
}

/* A regular expression read back (docs/adr/0149, D3): a text of at most
 * `capacity` UTF-8 bytes, as `sce_saved_read_string_bounded` reads one, that is
 * an I-Regexp whose automaton has at most `states` states. A machine never holds
 * another, and a restored one must not be the first to. `frames` holds
 * `frame_cap` frames, one per group the text opens at once: `capacity` of them
 * is always enough. */
static inline bool sce_saved_read_regexp(sce_jv_t v, const char *what, char *out, size_t capacity, uint32_t states,
                                         sce_iregexp_frame_t *frames, size_t frame_cap, sce_saved_error_t *err) {
    uint64_t counted = 0u;
    size_t stop = 0u;
    if (!sce_saved_read_string_bounded(v, what, out, capacity, err)) {
        return false;
    }
    switch (sce_iregexp_check(out, sce_text_length(out), frames, frame_cap, &counted, &stop)) {
    case SCE_IREGEXP_VALID:
        if (counted > (uint64_t)states) {
            return sce_saved_refuse(err, "'%s' is a regular expression of %llu states, past the %lu its type holds",
                                    what, (unsigned long long)counted, (unsigned long)states);
        }
        return true;
    case SCE_IREGEXP_INVALID:
        return sce_saved_refuse(err, "'%s' is no I-Regexp (RFC 9485): its grammar stops at byte %lu", what,
                                (unsigned long)stop);
    case SCE_IREGEXP_SHORT:
    default:
        return sce_saved_refuse(err, "'%s' opens more groups at once than the %lu frames its check was handed", what,
                                (unsigned long)frame_cap);
    }
}

/* The decoded bytes of a string, with room to take back the bytes a malformed
 * sequence read ahead and left unconsumed. */
typedef struct sce_saved_bytes_s {
    sce_jstr_t s;
    unsigned char held[4];
    uint8_t n_held;
} sce_saved_bytes_t;

static inline bool sce_saved_bytes_next_(sce_saved_bytes_t *b, unsigned char *out) {
    if (b->n_held > 0u) {
        *out = b->held[0];
        for (uint8_t i = 1u; i < b->n_held; ++i) {
            b->held[i - 1u] = b->held[i];
        }
        --b->n_held;
        return true;
    }
    return sce_jstr_next(&b->s, out);
}

/* The next code point of the decoded string; false at its end. */
static inline bool sce_saved_bytes_point_(sce_saved_bytes_t *b, uint32_t *point) {
    unsigned char seq[4];
    unsigned char c;
    size_t length;
    size_t got = 1u;
    if (!sce_saved_bytes_next_(b, &seq[0])) {
        return false;
    }
    if (seq[0] < 0x80u) {
        *point = seq[0];
        return true;
    }
    if (seq[0] >= 0xC2u && seq[0] <= 0xDFu) {
        length = 2u;
    } else if (seq[0] >= 0xE0u && seq[0] <= 0xEFu) {
        length = 3u;
    } else if (seq[0] >= 0xF0u && seq[0] <= 0xF4u) {
        length = 4u;
    } else {
        *point = 0xFFFDu;
        return true;
    }
    while (got < length && sce_saved_bytes_next_(b, &c)) {
        seq[got++] = c;
    }
    {
        size_t at = 0u;
        const uint32_t read = sce_utf8_next_code_point(seq, got, &at);
        /* What the sequence did not use is read again as the start of the next. */
        for (size_t i = got; i > at; --i) {
            for (uint8_t k = b->n_held; k > 0u; --k) {
                b->held[k] = b->held[k - 1u];
            }
            b->held[0] = seq[i - 1u];
            ++b->n_held;
        }
        *point = read;
    }
    return true;
}

/* A byte string read back from its Latin-1 text (`sce_saved_write_bytes`), only if
 * it holds no more than the `capacity` bytes the machine bounds it by. A character
 * past U+00FF is no byte, and is refused rather than cut. */
static inline bool sce_saved_read_bytes(sce_jv_t v, const char *what, uint8_t *out, size_t capacity, size_t *len,
                                        sce_saved_error_t *err) {
    sce_saved_bytes_t b;
    uint32_t point = 0u;
    size_t held = 0u;
    if (sce_jv_kind(v) != SCE_JSON_STRING) {
        return sce_saved_not_a_(v, what, "a text", err);
    }
    sce_jstr_init(&b.s, v);
    b.n_held = 0u;
    while (sce_saved_bytes_point_(&b, &point)) {
        if (point > 0xFFu) {
            return sce_saved_refuse(err, "'%s' holds U+%04X, which is past U+00FF and so no byte", what,
                                    (unsigned)point);
        }
        if (held < capacity) {
            out[held] = (uint8_t)point;
        }
        ++held;
    }
    if (held > capacity) {
        return sce_saved_refuse(err, "'%s' holds %lu bytes, past the %lu it is bounded by", what, (unsigned long)held,
                                (unsigned long)capacity);
    }
    *len = held;
    return true;
}

/* The field `name` of a saved record value: what a generated record reads each
 * field with. */
static inline bool sce_saved_field(sce_jv_t v, const char *record, const char *name, sce_jv_t *out,
                                   sce_saved_error_t *err) {
    if (sce_jv_kind(v) != SCE_JSON_OBJECT) {
        return sce_saved_refuse(err, "'%s' is not an object", record);
    }
    if (!sce_jv_get(v, name, out)) {
        return sce_saved_refuse(err, "'%s' has no field '%s'", record, name);
    }
    return true;
}

/* A list's element count, refused if it holds more than the `capacity` the machine
 * bounds it by, or if the value is no array. */
static inline bool sce_saved_list(sce_jv_t v, const char *what, size_t capacity, size_t *count,
                                  sce_saved_error_t *err) {
    size_t n = 0u;
    if (sce_jv_kind(v) != SCE_JSON_ARRAY) {
        return sce_saved_not_a_(v, what, "an array", err);
    }
    n = sce_jv_count(v);
    if (n > capacity) {
        return sce_saved_refuse(err, "'%s' holds %lu elements, past the %lu it is bounded by", what, (unsigned long)n,
                                (unsigned long)capacity);
    }
    *count = n;
    return true;
}

/* A list of a type that states a lower count (docs/adr/0086, section 15): its element
 * count as `sce_saved_list` reads it, refused too if it holds fewer than `least`, a count
 * no value of its type holds. A machine never holds fewer, and a restored one must not be
 * the first to; both counts are held before any element is read. */
static inline bool sce_saved_list_within(sce_jv_t v, const char *what, size_t least, size_t capacity, size_t *count,
                                         sce_saved_error_t *err) {
    if (!sce_saved_list(v, what, capacity, count, err)) {
        return false;
    }
    if (*count < least) {
        return sce_saved_refuse(err, "'%s' holds %lu elements, fewer than the %lu its type declares", what,
                                (unsigned long)*count, (unsigned long)least);
    }
    return true;
}

/* A union's tag (docs/adr/0092, section 6.1 item 7): the member a union's saved object
 * opens with, under the key `tag`, its value the declared name `variant` of the case the
 * value is in. The writer of the union opens the object, writes this, and then writes the
 * members of the case's record into the same object, so the tag stands beside them. */
static inline void sce_saved_write_union_tag(sce_jw_t *w, const char *tag, const char *variant) {
    sce_jw_key(w, tag);
    sce_jw_string(w, variant);
}

/* The case a saved union value is in, read before any field of the case, since the tag
 * says which fields follow (docs/adr/0092, section 4): the value must be an object whose
 * member `tag` is a text naming one of the `count` cases of `names`, in the tag enum's
 * order, and `*index` is its position there. `union_name` is the union's document, which
 * a tag that names no case of it is refused by. The case's record is then read from the
 * same object, whose tag it does not ask for. */
static inline bool sce_saved_read_union_tag(sce_jv_t v, const char *what, const char *tag, const char *union_name,
                                            const char *const *names, size_t count, size_t *index,
                                            sce_saved_error_t *err) {
    char declared[SCE_SAVED_ERROR_LEN / 2u];
    sce_jv_t held;
    if (!sce_saved_field(v, what, tag, &held, err)) {
        return false;
    }
    if (sce_jv_kind(held) != SCE_JSON_STRING) {
        return sce_saved_refuse(err, "'%s' has its tag '%s' as no text", what, tag);
    }
    for (size_t i = 0u; i < count; ++i) {
        if (sce_jv_string_is(held, names[i])) {
            *index = i;
            return true;
        }
    }
    (void)sce_jv_string(held, declared, sizeof(declared), NULL);
    return sce_saved_refuse(err, "'%s' (%s) is not a case of %s", what, declared, union_name);
}

/* An enum value read back from the name its document declares for the variant:
 * refused unless it is a text and one of `names`, by that name. `index` is its
 * position in `names`. `alias` is the enum, as the document imports it. */
static inline bool sce_saved_read_variant(sce_jv_t v, const char *what, const char *alias, const char *const *names,
                                          size_t count, size_t *index, sce_saved_error_t *err) {
    char declared[SCE_SAVED_ERROR_LEN / 2u];
    if (sce_jv_kind(v) != SCE_JSON_STRING) {
        return sce_saved_not_a_(v, what, "a text", err);
    }
    for (size_t i = 0u; i < count; ++i) {
        if (sce_jv_string_is(v, names[i])) {
            *index = i;
            return true;
        }
    }
    (void)sce_jv_string(v, declared, sizeof(declared), NULL);
    return sce_saved_refuse(err, "'%s' (%s) is not a variant of %s", what, declared, alias);
}

/* ── A session id ──────────────────────────────────────────────────────────── */

/* Whether `id` may be a session's id: an XML 1.0 Nmtoken, one name character or
 * more (production `Nmtoken`, fifth edition), `_sessionid` being one and another
 * session addressing this one as `#_scxml_<id>`. False with the reason in `err`.
 * The rule is the one a host's id is judged by (`sce/session_id.h`). */
static inline bool sce_saved_session_id_ok(const char *id, sce_saved_error_t *err) {
    uint32_t point = 0u;
    if (id[0] == '\0') {
        return sce_saved_refuse(err, "the session id is empty, and a session id is one name character or more (an "
                                     "XML Nmtoken)");
    }
    if (!sce_session_id_is_nmtoken(id, &point)) {
        return sce_saved_refuse(err,
                                "the session id holds U+%04X, which is not a name character: a session id is an "
                                "XML Nmtoken (letters, digits, '.', '-', '_', ':')",
                                (unsigned)point);
    }
    return true;
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_SAVED_VALUES_H */
