/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * The wire form of a `sce-static` machine's values (docs/SCE_ACCEPTED_SUBSET.md
 * §2.15) — the JSON object a `<donedata>` or a `<send>` carries as the data of
 * its event, built with no script engine from the machine's own fields.
 *
 * A value is a `sce_forge_wire_value_t`: the typed value of the data model, which
 * is what the pair's JSON value is written from. A pair is written whole or not at
 * all, so a value that failed is left out and the others still cross (§scxml-5.7.1).
 * The object is written into a buffer the caller owns; one that does not fit it
 * is reported by `sce_forge_wire_end`, and the buffer then holds `{}`, never a
 * truncated object.
 */
#ifndef SCE_C_FORGE_WIRE_H
#define SCE_C_FORGE_WIRE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/iregexp.h"
#include "sce/text.h"

/* How a real is written: handed whole to the seam `_sce_real_text`, which the
 * runtime's text unit defines with the one spelling every engine writes, since a
 * machine's core formats no real itself (docs/adr/0110, D1). In the runtime's
 * own include directory because the typed payload of a machine with no
 * `sce-static` datamodel writes one too. */
#include <sce/real_text.h>

#include "sce/c/forge/bytes.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef enum {
    SCE_FORGE_WIRE_BOOL,
    SCE_FORGE_WIRE_INT,
    SCE_FORGE_WIRE_UINT,
    /* A 64-bit integer: the text of its digits as JSON, a string, because a number
     * past 2^53 is not exact on an engine that reads it through a double. */
    SCE_FORGE_WIRE_WIDE_INT,
    SCE_FORGE_WIRE_WIDE_UINT,
    SCE_FORGE_WIRE_REAL,
    SCE_FORGE_WIRE_STRING,
    SCE_FORGE_WIRE_BYTES,
    /* An absent value of an optional one (docs/adr/0055): JSON `null`, the one
     * spelling of absence, never a key left out. */
    SCE_FORGE_WIRE_NULL
} sce_forge_wire_kind_t;

/* One value of the data model, as it crosses. */
typedef struct {
    sce_forge_wire_kind_t kind;

    union {
        bool b;
        int64_t i;
        uint64_t u;
        double r;
        const char *s;
        sce_forge_bytes_view_t bytes;
    } as;
} sce_forge_wire_value_t;

static inline sce_forge_wire_value_t sce_forge_wire_bool(bool v) {
    sce_forge_wire_value_t value;
    memset(&value, 0, sizeof(value));
    value.kind = SCE_FORGE_WIRE_BOOL;
    value.as.b = v;
    return value;
}

static inline sce_forge_wire_value_t sce_forge_wire_int(int64_t v) {
    sce_forge_wire_value_t value;
    memset(&value, 0, sizeof(value));
    value.kind = SCE_FORGE_WIRE_INT;
    value.as.i = v;
    return value;
}

static inline sce_forge_wire_value_t sce_forge_wire_uint(uint64_t v) {
    sce_forge_wire_value_t value;
    memset(&value, 0, sizeof(value));
    value.kind = SCE_FORGE_WIRE_UINT;
    value.as.u = v;
    return value;
}

/* A 64-bit integer, which crosses as the text of its digits. */
static inline sce_forge_wire_value_t sce_forge_wire_wide_int(int64_t v) {
    sce_forge_wire_value_t value;
    memset(&value, 0, sizeof(value));
    value.kind = SCE_FORGE_WIRE_WIDE_INT;
    value.as.i = v;
    return value;
}

static inline sce_forge_wire_value_t sce_forge_wire_wide_uint(uint64_t v) {
    sce_forge_wire_value_t value;
    memset(&value, 0, sizeof(value));
    value.kind = SCE_FORGE_WIRE_WIDE_UINT;
    value.as.u = v;
    return value;
}

/* A 64-bit real. Only the 64-bit form is pinned by the contract below, so a
 * 32-bit real is handed to this as the double it widens to, which is exact: the
 * generator writes the cast, and the single nearest 0.1 crosses as
 * 0.10000000149011612, the number it is. */
static inline sce_forge_wire_value_t sce_forge_wire_real(double v) {
    sce_forge_wire_value_t value;
    memset(&value, 0, sizeof(value));
    value.kind = SCE_FORGE_WIRE_REAL;
    value.as.r = v;
    return value;
}

static inline sce_forge_wire_value_t sce_forge_wire_string(const char *v) {
    sce_forge_wire_value_t value;
    memset(&value, 0, sizeof(value));
    value.kind = SCE_FORGE_WIRE_STRING;
    value.as.s = v;
    return value;
}

/* A byte string, which crosses as its byte-exact Latin-1 text: each byte is the
 * character of that code point (docs/adr/0005, decision 2). It is held with its
 * length because a string is NUL-terminated and a byte string may hold a 0x00. */
static inline sce_forge_wire_value_t sce_forge_wire_bytes(sce_forge_bytes_view_t v) {
    sce_forge_wire_value_t value;
    memset(&value, 0, sizeof(value));
    value.kind = SCE_FORGE_WIRE_BYTES;
    value.as.bytes = v;
    return value;
}

/* An absent value (docs/adr/0055), which crosses as `null`: a writer always
 * writes the key, so a reader never takes a sender that knows the field for one
 * whose revision does not have it. An optional value crosses as this when it is
 * absent and as the value of its type when it is present (`sce/c/forge/optional.h`). */
static inline sce_forge_wire_value_t sce_forge_wire_null(void) {
    sce_forge_wire_value_t value;
    memset(&value, 0, sizeof(value));
    value.kind = SCE_FORGE_WIRE_NULL;
    return value;
}

/* The object being written: `buf` holds `len` bytes of it, `cap` is its size.
 *
 * The pairs of a name that repeats are written one after another (the generator
 * lists them sorted by name, a name's values in document order), so what is
 * remembered of the last pair is all it takes to collect them into one array:
 * its key, where its value begins, and how many values the key holds so far. */
typedef struct {
    char *buf;
    size_t cap;
    size_t len;
    bool any;
    bool overflow;
    const char *last_key;
    size_t last_value_at;
    size_t last_count;
    /* The containers open inside a pair's value (docs/adr/0086, section 5.3): how
       deep the writer is, and, one bit per depth, whether the container there has
       written anything yet and whether it is an object rather than an array. */
    uint32_t depth;
    uint32_t any_at;
    uint32_t object_at;
} sce_forge_wire_t;

/* How deep a value a pair writes may nest: one bit of `any_at` and `object_at` per
   level. A type nested deeper is refused by the build, and a writer asked for one
   more level marks the object as not fitting, never as written. */
#define SCE_FORGE_WIRE_MAX_DEPTH 31u

static inline void sce_forge_wire_put(sce_forge_wire_t *w, const char *text, size_t n) {
    if (w->overflow || w->len + n >= w->cap) {
        w->overflow = true;
        return;
    }
    memcpy(w->buf + w->len, text, n);
    w->len += n;
}

/* Start one value alone in `buf`, of `cap` bytes, with no object around it: the
 * value is written bare, by the writers a pair's value is written by (a scalar by
 * `sce_forge_wire_put_value`, a composed value by the container writers below), and
 * `sce_forge_wire_end_value` finishes it. What a request that carries each pair as
 * text only is handed for a composed pair: its JSON, written where nothing else is. */
static inline void sce_forge_wire_begin_value(sce_forge_wire_t *w, char *buf, size_t cap) {
    w->buf = buf;
    w->cap = cap;
    w->len = 0;
    w->any = false;
    w->overflow = false;
    w->last_key = NULL;
    w->last_value_at = 0;
    w->last_count = 0;
    w->depth = 0u;
    w->any_at = 0u;
    w->object_at = 0u;
}

/* Start an object in `buf`, of `cap` bytes. */
static inline void sce_forge_wire_begin(sce_forge_wire_t *w, char *buf, size_t cap) {
    sce_forge_wire_begin_value(w, buf, cap);
    sce_forge_wire_put(w, "{", 1u);
}

/* One byte of a JSON string's body: `"`, `\` and the control characters
 * escaped, every other byte — a byte of UTF-8 included — as it is. */
static inline void sce_forge_wire_put_char(sce_forge_wire_t *w, unsigned char c) {
    char escaped[7];
    sce_text_writer_t text;
    switch (c) {
    case '"':
        sce_forge_wire_put(w, "\\\"", 2u);
        break;
    case '\\':
        sce_forge_wire_put(w, "\\\\", 2u);
        break;
    case '\n':
        sce_forge_wire_put(w, "\\n", 2u);
        break;
    case '\r':
        sce_forge_wire_put(w, "\\r", 2u);
        break;
    case '\t':
        sce_forge_wire_put(w, "\\t", 2u);
        break;
    default:
        if (c < 0x20u) {
            text = sce_text_writer(escaped, sizeof(escaped));
            SCE_TEXT_PUT_LITERAL(&text, "\\u");
            sce_text_put_hex(&text, (uint64_t)c, 4u);
            sce_forge_wire_put(w, escaped, 6u);
        } else {
            sce_forge_wire_put(w, (const char *)&c, 1u);
        }
        break;
    }
}

/* The text of a string as a JSON string's body. */
static inline void sce_forge_wire_put_text(sce_forge_wire_t *w, const char *text) {
    for (const char *p = text; *p != '\0'; ++p) {
        sce_forge_wire_put_char(w, (unsigned char)*p);
    }
}

/* The two bytes of UTF-8 a byte above 0x7F is, as the character of its code
 * point, written to `out`. */
static inline void sce_forge_wire_latin1_utf8(unsigned char byte, char out[2]) {
    out[0] = (char)(0xC0u | (byte >> 6));
    out[1] = (char)(0x80u | (byte & 0x3Fu));
}

/* A byte string as a JSON string's body: each byte is the character of its code
 * point, which above 0x7F is two bytes of UTF-8 and below it is written as any
 * text is. */
static inline void sce_forge_wire_put_bytes(sce_forge_wire_t *w, sce_forge_bytes_view_t bytes) {
    for (size_t i = 0u; i < bytes.len; ++i) {
        const unsigned char c = bytes.data[i];
        if (c < 0x80u) {
            sce_forge_wire_put_char(w, c);
        } else {
            char utf8[2];
            sce_forge_wire_latin1_utf8(c, utf8);
            sce_forge_wire_put(w, utf8, 2u);
        }
    }
}

/* A value as JSON: what a pair's value, and the whole of an event's data when a
 * `<send>`'s `<content expr>` names one value, are written as. */
static inline void sce_forge_wire_put_value(sce_forge_wire_t *w, sce_forge_wire_value_t value) {
    char number[64];
    switch (value.kind) {
    case SCE_FORGE_WIRE_BOOL:
        sce_forge_wire_put(w, value.as.b ? "true" : "false", value.as.b ? 4u : 5u);
        break;
    case SCE_FORGE_WIRE_INT:
        sce_forge_wire_put(w, number, sce_text_of_i64(value.as.i, number, sizeof(number)));
        break;
    case SCE_FORGE_WIRE_UINT:
        sce_forge_wire_put(w, number, sce_text_of_u64(value.as.u, number, sizeof(number)));
        break;
    case SCE_FORGE_WIRE_WIDE_INT:
        sce_forge_wire_put(w, "\"", 1u);
        sce_forge_wire_put(w, number, sce_text_of_i64(value.as.i, number, sizeof(number)));
        sce_forge_wire_put(w, "\"", 1u);
        break;
    case SCE_FORGE_WIRE_WIDE_UINT:
        sce_forge_wire_put(w, "\"", 1u);
        sce_forge_wire_put(w, number, sce_text_of_u64(value.as.u, number, sizeof(number)));
        sce_forge_wire_put(w, "\"", 1u);
        break;
    case SCE_FORGE_WIRE_REAL:
        /* JSON has no spelling for a value that is not finite: it crosses as
         * `null`, and as `NaN` / `Infinity` / `-Infinity` where a request carries
         * text (`sce_forge_wire_text`). */
        if (value.as.r - value.as.r != 0.0) {
            sce_forge_wire_put(w, "null", 4u);
        } else if (_sce_real_text(value.as.r, number, sizeof(number)) != 0u) {
            sce_forge_wire_put(w, number, sce_text_length(number));
        } else {
            w->overflow = true;
        }
        break;
    case SCE_FORGE_WIRE_STRING:
        sce_forge_wire_put(w, "\"", 1u);
        sce_forge_wire_put_text(w, value.as.s);
        sce_forge_wire_put(w, "\"", 1u);
        break;
    case SCE_FORGE_WIRE_BYTES:
        sce_forge_wire_put(w, "\"", 1u);
        sce_forge_wire_put_bytes(w, value.as.bytes);
        sce_forge_wire_put(w, "\"", 1u);
        break;
    case SCE_FORGE_WIRE_NULL:
        sce_forge_wire_put(w, "null", 4u);
        break;
    }
}

/* End the array the last key's values were collected into, when it holds more
 * than one: a name with a single value is written as that value alone. */
static inline void sce_forge_wire_close_array(sce_forge_wire_t *w) {
    if (w->last_count > 1u) {
        sce_forge_wire_put(w, "]", 1u);
    }
    w->last_count = 0;
}

/* One pair: `key` is the JSON text of the name, quotes included, which the
 * generator has already escaped, and a string literal, so that the pointer
 * outlives the object.
 *
 * A name that repeats collects its values, in the order they are written, into
 * one array (ARCHITECTURE.md, "JSON Object Key Order"; W3C SCXML test178): the
 * second value of a key turns the first into the array's first element, which
 * moves its text up one byte for the `[`. A key that has one value only — the
 * others failed to compute and were left out — is that value, not an array of
 * one. */
/* Start the pair `key` of the top object, a scalar one or a container one: end the
 * array the last key's values were collected into, then write the separator and the
 * key. */
static inline void sce_forge_wire_key(sce_forge_wire_t *w, const char *key) {
    if (w->any) {
        sce_forge_wire_close_array(w);
        sce_forge_wire_put(w, ",", 1u);
    }
    w->any = true;
    sce_forge_wire_put(w, key, sce_text_length(key));
    sce_forge_wire_put(w, ":", 1u);
}

static inline void sce_forge_wire_pair(sce_forge_wire_t *w, const char *key, sce_forge_wire_value_t value) {
    if (w->overflow) {
        return;
    }
    if (w->depth != 0u) {
        /* A pair belongs to the top object; inside a container it is a member. */
        w->overflow = true;
        return;
    }
    if (w->any && w->last_key != NULL && sce_text_compare(w->last_key, key) == 0) {
        if (w->last_count == 1u) {
            if (w->len + 1u >= w->cap) {
                w->overflow = true;
                return;
            }
            memmove(w->buf + w->last_value_at + 1u, w->buf + w->last_value_at, w->len - w->last_value_at);
            w->buf[w->last_value_at] = '[';
            w->len += 1u;
        }
        sce_forge_wire_put(w, ",", 1u);
        sce_forge_wire_put_value(w, value);
        w->last_count += 1u;
        return;
    }
    sce_forge_wire_key(w, key);
    w->last_key = key;
    w->last_value_at = w->len;
    w->last_count = 1u;
    sce_forge_wire_put_value(w, value);
}

/* ── A pair whose value is a list or a record (docs/adr/0086, section 5.3) ──
 *
 * `sce_forge_wire_pair_open` starts a pair whose value is an array (`'['`) or an
 * object (`'{'`); inside it, `sce_forge_wire_element` writes an array's element and
 * `sce_forge_wire_member` an object's member, `..._open` of either starts a
 * container nested there, and `sce_forge_wire_close` ends the innermost container.
 * An array keeps its order; the generator lists an object's members sorted by their
 * name's bytes once, as it lists the pairs (ARCHITECTURE.md, "JSON Object Key
 * Order", at every depth). A key is the JSON text of the name, quotes included, a
 * string literal the generator has already escaped. A pair whose value is a
 * container is never collected into the array of a name that repeats. */

/* Write the separator an element or a member of the innermost container needs. */
static inline void sce_forge_wire_next_in_container(sce_forge_wire_t *w) {
    const uint32_t bit = (uint32_t)1u << w->depth;
    if ((w->any_at & bit) != 0u) {
        sce_forge_wire_put(w, ",", 1u);
    }
    w->any_at |= bit;
}

/* Open a container, `'['` or `'{'`, one level deeper. */
static inline void sce_forge_wire_open_container(sce_forge_wire_t *w, char open) {
    if (w->depth >= SCE_FORGE_WIRE_MAX_DEPTH || (open != '[' && open != '{')) {
        w->overflow = true;
        return;
    }
    sce_forge_wire_put(w, &open, 1u);
    w->depth += 1u;
    const uint32_t bit = (uint32_t)1u << w->depth;
    w->any_at &= ~bit;
    if (open == '{') {
        w->object_at |= bit;
    } else {
        w->object_at &= ~bit;
    }
}

/* A pair of the top object whose value is a container, `'['` or `'{'`. */
static inline void sce_forge_wire_pair_open(sce_forge_wire_t *w, const char *key, char open) {
    if (w->overflow) {
        return;
    }
    if (w->depth != 0u) {
        /* A pair belongs to the top object; inside a container it is a member. */
        w->overflow = true;
        return;
    }
    sce_forge_wire_key(w, key);
    w->last_key = NULL;
    w->last_count = 0;
    sce_forge_wire_open_container(w, open);
}

/* An element of the innermost container, which is an array. */
static inline void sce_forge_wire_element(sce_forge_wire_t *w, sce_forge_wire_value_t value) {
    if (w->depth == 0u || (w->object_at & ((uint32_t)1u << w->depth)) != 0u) {
        w->overflow = true;
        return;
    }
    sce_forge_wire_next_in_container(w);
    sce_forge_wire_put_value(w, value);
}

/* An element of the innermost array that is itself a container. */
static inline void sce_forge_wire_element_open(sce_forge_wire_t *w, char open) {
    if (w->depth == 0u || (w->object_at & ((uint32_t)1u << w->depth)) != 0u) {
        w->overflow = true;
        return;
    }
    sce_forge_wire_next_in_container(w);
    sce_forge_wire_open_container(w, open);
}

/* A member of the innermost container, which is an object. */
static inline void sce_forge_wire_member(sce_forge_wire_t *w, const char *key, sce_forge_wire_value_t value) {
    if (w->depth == 0u || (w->object_at & ((uint32_t)1u << w->depth)) == 0u) {
        w->overflow = true;
        return;
    }
    sce_forge_wire_next_in_container(w);
    sce_forge_wire_put(w, key, sce_text_length(key));
    sce_forge_wire_put(w, ":", 1u);
    sce_forge_wire_put_value(w, value);
}

/* A member of the innermost object whose value is itself a container. */
static inline void sce_forge_wire_member_open(sce_forge_wire_t *w, const char *key, char open) {
    if (w->depth == 0u || (w->object_at & ((uint32_t)1u << w->depth)) == 0u) {
        w->overflow = true;
        return;
    }
    sce_forge_wire_next_in_container(w);
    sce_forge_wire_put(w, key, sce_text_length(key));
    sce_forge_wire_put(w, ":", 1u);
    sce_forge_wire_open_container(w, open);
}

/* End the innermost container. */
static inline void sce_forge_wire_close(sce_forge_wire_t *w) {
    if (w->depth == 0u) {
        w->overflow = true;
        return;
    }
    const uint32_t bit = (uint32_t)1u << w->depth;
    sce_forge_wire_put(w, (w->object_at & bit) != 0u ? "}" : "]", 1u);
    w->any_at &= ~bit;
    w->object_at &= ~bit;
    w->depth -= 1u;
}

/* ── A composed value written part by part (docs/adr/0086, section 5.3) ──
 *
 * A machine's writer of a composed value is the statements its type's walk spells,
 * one part at a time, wherever the value stands: `sce_forge_wire_pair_key` names
 * the pair of the top object the value is, and the statements after it write the
 * value bare. A part that is a scalar is `sce_forge_wire_put_value`; a list or a
 * record opens its container with `sce_forge_wire_open_container`, writes the
 * separator before each element or member with `sce_forge_wire_next_in_container`
 * (a member's key and its colon after it, by `sce_forge_wire_put`), and ends it
 * with `sce_forge_wire_close`. A value past a bound its type declares is refused
 * whole by `sce_forge_wire_refuse`, never cut. */

/* Start the pair `key` of the top object, whose value the statements after it
 * write bare: a pair whose value is a composed value, which is never collected into
 * the array of a name that repeats. */
static inline void sce_forge_wire_pair_key(sce_forge_wire_t *w, const char *key) {
    if (w->overflow) {
        return;
    }
    if (w->depth != 0u) {
        /* A pair belongs to the top object; inside a container it is a member. */
        w->overflow = true;
        return;
    }
    sce_forge_wire_key(w, key);
    w->last_key = NULL;
    w->last_count = 0;
}

/* Refuse the object being written: a part of it is a value its type does not hold
 * (a list longer than its bound, a text with no end inside its buffer, an enum value
 * no variant names). The object is then one that does not fit, which
 * `sce_forge_wire_end` reports, and the buffer holds `{}`. */
static inline void sce_forge_wire_refuse(sce_forge_wire_t *w) {
    w->overflow = true;
}

/* Where the next byte of the object will be written: the mark a writer takes
 * before a value, so the text of that value alone can be read back after it
 * (`sce_forge_wire_copy_since`). */
static inline size_t sce_forge_wire_mark(const sce_forge_wire_t *w) {
    return w->len;
}

/* The text written since `mark`, copied into `out` of `cap` bytes and
 * terminated: the JSON of one value as the object carries it, which a request
 * that carries each pair as text too hands on (a send a host serves). False,
 * with `out` holding the empty string, when the object was refused or the text
 * does not fit `out`; never a text cut short. */
static inline bool sce_forge_wire_copy_since(const sce_forge_wire_t *w, size_t mark, char *out, size_t cap) {
    if (cap == 0u) {
        return false;
    }
    out[0] = '\0';
    if (w->overflow || mark > w->len || w->len - mark >= cap) {
        return false;
    }
    memcpy(out, w->buf + mark, w->len - mark);
    out[w->len - mark] = '\0';
    return true;
}

/* Finish the value `sce_forge_wire_begin_value` started, terminated. False when it
 * was refused, did not fit the buffer or left a container open, and the buffer
 * then holds the empty string, never a value cut short (truncated JSON does not
 * parse, so it would arrive as some other value). */
static inline bool sce_forge_wire_end_value(sce_forge_wire_t *w) {
    if (w->cap == 0u) {
        return false;
    }
    if (w->overflow || w->depth != 0u) {
        w->buf[0] = '\0';
        return false;
    }
    w->buf[w->len] = '\0';
    return true;
}

/* One value alone, as the JSON text of an event's data, written into `buf` of
 * `cap` bytes. False when it did not fit, and `buf` then holds the empty string,
 * never a truncated value (truncated JSON does not parse, so it would arrive as
 * some other value). */
static inline bool sce_forge_wire_json(sce_forge_wire_value_t value, char *buf, size_t cap) {
    sce_forge_wire_t w;
    sce_forge_wire_begin_value(&w, buf, cap);
    sce_forge_wire_put_value(&w, value);
    return sce_forge_wire_end_value(&w);
}

/* The text a value crosses as where a request carries it as text — a host's
 * `params` — written into `buf` of `cap` bytes: `true` / `false` for a bool, the
 * decimal digits of an integer, a real as ECMAScript spells it (`NaN` and the
 * infinities included), and a string as itself. False when it did not
 * fit, and `buf` then holds the empty string, never a truncated value. */
static inline bool sce_forge_wire_text(sce_forge_wire_value_t value, char *buf, size_t cap) {
    if (cap == 0u) {
        return false;
    }
    switch (value.kind) {
    case SCE_FORGE_WIRE_BOOL:
        return sce_text_place(value.as.b ? "true" : "false", value.as.b ? 4u : 5u, buf, cap) != 0u;
    case SCE_FORGE_WIRE_INT:
    case SCE_FORGE_WIRE_WIDE_INT:
        return sce_text_of_i64(value.as.i, buf, cap) != 0u;
    case SCE_FORGE_WIRE_UINT:
    case SCE_FORGE_WIRE_WIDE_UINT:
        return sce_text_of_u64(value.as.u, buf, cap) != 0u;
    case SCE_FORGE_WIRE_REAL:
        return _sce_real_text(value.as.r, buf, cap) != 0u;
    case SCE_FORGE_WIRE_STRING: {
        /* The empty string is placed whole with a length of 0, as is no other. */
        const size_t n = sce_text_length(value.as.s);
        return sce_text_place(value.as.s, n, buf, cap) == n;
    }
    case SCE_FORGE_WIRE_BYTES: {
        /* The Latin-1 text of the bytes: a byte above 0x7F is the two bytes of its
         * character. A request carries text as a C string, which cannot hold a
         * 0x00, so a byte string that holds one is refused and not cut short
         * where the first would end it. */
        size_t at = 0u;
        for (size_t i = 0u; i < value.as.bytes.len; ++i) {
            const unsigned char c = value.as.bytes.data[i];
            const size_t needed = c < 0x80u ? 1u : 2u;
            if (c == 0u || needed >= cap - at) {
                buf[0] = '\0';
                return false;
            }
            if (c < 0x80u) {
                buf[at] = (char)c;
            } else {
                sce_forge_wire_latin1_utf8(c, buf + at);
            }
            at += needed;
        }
        buf[at] = '\0';
        return true;
    }
    case SCE_FORGE_WIRE_NULL:
        /* Text has no spelling for an absent value: the build refuses an optional
         * value where a request carries text (docs/adr/0055, section 2), so one
         * that reaches here is refused and not written as some text. */
        buf[0] = '\0';
        return false;
    }
    /* A kind no case names is not a value the data model holds. */
    buf[0] = '\0';
    return false;
}

/* `n` values joined into one string, written into `buf` of `cap` bytes — what
 * `a + b` is when either operand is a string (ECMA-262 §13.15.3): each part is
 * written as `sce_forge_wire_text` writes it, a string as itself and an integer
 * as its decimal digits. The generator sizes `buf` as the sum of the bounds the
 * data model declares for the parts, plus the terminator, so every part fits;
 * a part that did not would leave the empty string, never a truncated join.
 * Returns the length of the text `buf` holds, so a statement that copies it from
 * there does not measure it again. */
static inline size_t sce_forge_concat_length(char *buf, size_t cap, const sce_forge_wire_value_t *parts, size_t n) {
    size_t len = 0u;
    if (cap == 0u) {
        return 0u;
    }
    buf[0] = '\0';
    for (size_t i = 0u; i < n; ++i) {
        if (!sce_forge_wire_text(parts[i], buf + len, cap - len)) {
            buf[0] = '\0';
            return 0u;
        }
        len += sce_text_length(buf + len);
    }
    return len;
}

/* The same join, answered as `buf`, so the call is an expression a statement can
 * read. */
static inline char *sce_forge_concat_into(char *buf, size_t cap, const sce_forge_wire_value_t *parts, size_t n) {
    (void)sce_forge_concat_length(buf, cap, parts, n);
    return buf;
}

/* The two, with the parts written where they are called: the buffer is the
 * caller's (the part of a machine's own the generator sizes), and the parts are
 * `sce_forge_wire_*` values. `SCE_FORGE_CONCAT` is the text, for an expression
 * that reads it, and `SCE_FORGE_CONCAT_LENGTH` its length, for a statement that
 * stores it. */
#define SCE_FORGE_CONCAT(buf, cap, ...)                                                                                \
    sce_forge_concat_into((buf), (cap), (const sce_forge_wire_value_t[]){__VA_ARGS__},                                 \
                          sizeof((const sce_forge_wire_value_t[]){__VA_ARGS__}) / sizeof(sce_forge_wire_value_t))
#define SCE_FORGE_CONCAT_LENGTH(buf, cap, ...)                                                                         \
    sce_forge_concat_length((buf), (cap), (const sce_forge_wire_value_t[]){__VA_ARGS__},                               \
                            sizeof((const sce_forge_wire_value_t[]){__VA_ARGS__}) / sizeof(sce_forge_wire_value_t))

/* Finish the object. False when it did not fit the buffer, which then holds `{}`. */
static inline bool sce_forge_wire_end(sce_forge_wire_t *w) {
    if (w->depth != 0u) {
        /* A container left open is a value written in part, never one written. */
        w->overflow = true;
    }
    sce_forge_wire_close_array(w);
    if (!w->overflow) {
        sce_forge_wire_put(w, "}", 1u);
    }
    if (w->overflow) {
        if (w->cap >= 3u) {
            memcpy(w->buf, "{}", 3u);
        } else if (w->cap > 0u) {
            w->buf[0] = '\0';
        }
        return false;
    }
    w->buf[w->len] = '\0';
    return true;
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_C_FORGE_WIRE_H */
