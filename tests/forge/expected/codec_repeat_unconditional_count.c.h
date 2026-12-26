// SCE-MAP: codec_repeat_unconditional_count:34 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CODEC_REPEAT_UNCONDITIONAL_COUNT_H
#define SCE_C_GENERATED_CODEC_REPEAT_UNCONDITIONAL_COUNT_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/text.h"

#include "sce/c/forge/codec.h"
#include "sce/c/forge/optional.h"  /* a field gated by `sce:present-if`, docs/adr/0055 */
#include "codec_repeat_elem.h"

#define CODEC_REPEAT_UNCONDITIONAL_COUNT_MIN_BYTES 2
#define CODEC_REPEAT_UNCONDITIONAL_COUNT_MAX_BYTES 258

#ifndef CODEC_REPEAT_ELEM_LIST_64
#define CODEC_REPEAT_ELEM_LIST_64
/* A list of at most 64 entries of codec_repeat_elem_t. */
typedef struct {
    size_t len;
    codec_repeat_elem_t data[64];
} codec_repeat_elem_list_64_t;

/* The list of the `len` elements at `data`, which the build proved fit its bound. */
static inline codec_repeat_elem_list_64_t codec_repeat_elem_list_64_of(const codec_repeat_elem_t *data, size_t len) {
    codec_repeat_elem_list_64_t value = { .len = 0u };
    for (size_t i = 0u; i < len && i < 64u; ++i) {
        value.data[i] = data[i];
    }
    value.len = len < 64u ? len : 64u;
    return value;
}
#endif

#ifndef CODEC_REPEAT_ELEM_LIST_64
#define CODEC_REPEAT_ELEM_LIST_64
/* A list of at most 64 entries of codec_repeat_elem_t. */
typedef struct {
    size_t len;
    codec_repeat_elem_t data[64];
} codec_repeat_elem_list_64_t;

/* The list of the `len` elements at `data`, which the build proved fit its bound. */
static inline codec_repeat_elem_list_64_t codec_repeat_elem_list_64_of(const codec_repeat_elem_t *data, size_t len) {
    codec_repeat_elem_list_64_t value = { .len = 0u };
    for (size_t i = 0u; i < len && i < 64u; ++i) {
        value.data[i] = data[i];
    }
    value.len = len < 64u ? len : 64u;
    return value;
}
#endif

/* The `links` and `weights` lists of the `options_h` group of codec_repeat_unconditional_count_t,
 * of one count, which the frame writes once for both (docs/adr/0065 §6
 * R5). A value whose two lists differ in count is no value of
 * codec_repeat_unconditional_count_t: its check refuses it. */
typedef struct {
    codec_repeat_elem_list_64_t first;
    codec_repeat_elem_list_64_t second;
} codec_repeat_unconditional_count_options_h_links_weights_t;

/* The arms of the `options_h` group of codec_repeat_unconditional_count_t (docs/adr/0065 §6 R4). */
typedef enum {
    CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_H,
    CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_NOT_H,
} codec_repeat_unconditional_count_options_h_kind_t;

/* The `options_h` group of codec_repeat_unconditional_count_t where `options.H` holds: the members present
 * then. */
typedef struct {
    codec_repeat_unconditional_count_options_h_links_weights_t links_weights;
} codec_repeat_unconditional_count_options_h_h_t;

/* The `options_h` group of codec_repeat_unconditional_count_t where `options.H` does not hold: the members present
 * then. */
typedef struct {
    codec_repeat_elem_list_64_t links;
} codec_repeat_unconditional_count_options_h_not_h_t;

/* The `options_h` group of codec_repeat_unconditional_count_t: the arm the value holds, which `kind`
 * names, each the members present while the gates hold its values
 * (docs/adr/0065 §6 R4). */
typedef struct {
    codec_repeat_unconditional_count_options_h_kind_t kind;
    union {
        codec_repeat_unconditional_count_options_h_h_t h;
        codec_repeat_unconditional_count_options_h_not_h_t not_h;
    } arm;
} codec_repeat_unconditional_count_options_h_t;


typedef struct {
    uint8_t options;
    codec_repeat_unconditional_count_options_h_t options_h;
} codec_repeat_unconditional_count_t;

/* Decode the next frame from `cursor`. Returns SCE_FORGE_CODEC_OK on
 * success and advances `cursor`; returns SCE_FORGE_CODEC_NEED_MORE_BYTES
 * (without advancing) when the cursor's tail is shorter than the
 * declared minimum frame (RFC §synth-5-B). VLE codecs may also
 * return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW. */
static inline sce_forge_codec_status_t codec_repeat_unconditional_count_decode(sce_forge_cursor_t *cursor, codec_repeat_unconditional_count_t *out) {
    /* Streaming cursor decode (SSOT selection: `needs_streaming`).
     * The positional `raw[byte_off]` path is valid only when every
     * field's absolute offset is fixed at codegen time; this branch
     * handles every codec where it is not — present-if-gated fields
     * (runtime presence; C11 stores plain `T` with `_len = 0` for absent
     * bytes, the carrier flag bit being the truth), VLE / repeat /
     * TLV-chain / embed fields (runtime width), and a fixed field after a
     * variable-length payload (offset depends on the payload length).
     * Each field reads its own bytes and advances past what it consumed.
     * Per-field `is_repeat` / `is_tlv_chain` / `is_embed` route to their
     * dedicated helpers; every other field flows through
     * `present_if_decode_stmt`. */
    {
        const uint8_t *raw = sce_forge_cursor_peek(cursor, 1);
        if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        out->options = raw[0];
        if (!sce_forge_cursor_advance(cursor, 1)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    uint8_t _d_links_len;
    {
        const uint8_t *raw = sce_forge_cursor_peek(cursor, 1);
        if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        _d_links_len = raw[0];
        if (!sce_forge_cursor_advance(cursor, 1)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    /* The `options_h` group the gates the decode read select (docs/adr/0065
     * §6 R4), opened before the members it reads in place. */
    memset(&out->options_h, 0, sizeof out->options_h);
    codec_repeat_elem_list_64_t *_g_links = NULL;
    codec_repeat_elem_list_64_t *_g_weights = NULL;
    do {
    if (((((uint64_t)out->options >> 0) & 1u) != 0)) {
        out->options_h.kind = CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_H;
        _g_links = &out->options_h.arm.h.links_weights.first;
        _g_weights = &out->options_h.arm.h.links_weights.second;
        break;
    }
        out->options_h.kind = CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_NOT_H;
        _g_links = &out->options_h.arm.not_h.links;
    } while (0);
    {
        if (_d_links_len > 64) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        size_t _n = (size_t)_d_links_len;
        for (size_t _i = 0; _i < _n; ++_i) {
            sce_forge_codec_status_t _st = codec_repeat_elem_decode(cursor, &_g_links->data[_i]);
            if (_st != SCE_FORGE_CODEC_OK) return _st;
        }
        _g_links->len = _n;
    }
    if ((out->options & 0x01) != 0) {
        if (_d_links_len > 64) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        size_t _n = (size_t)_d_links_len;
        for (size_t _i = 0; _i < _n; ++_i) {
            sce_forge_codec_status_t _st = codec_repeat_elem_decode(cursor, &_g_weights->data[_i]);
            if (_st != SCE_FORGE_CODEC_OK) return _st;
        }
        _g_weights->len = _n;
    }
    return SCE_FORGE_CODEC_OK;
}

/* The `links` element of codec_repeat_unconditional_count_t: a list of 0 to 64 entries of codec_repeat_elem_t,
 * walked where it is held, which outlives the list. A list is made by
 * codec_repeat_unconditional_count_links_list_make, which walks it once, counts its entries and refuses one
 * outside the bound, so every list holds it (docs/adr/0081 §2) and the
 * encode over a source writes its `count` entries, refusing nothing of
 * the count. */
typedef struct {
    const sce_forge_walk_t *walk;
    const void *ctx;
    const codec_repeat_elem_source_t *entry;
    size_t count;
} codec_repeat_unconditional_count_links_list_t;

/* Make `*out` the list `walk` presents over `ctx`, each entry a source of
 * codec_repeat_elem_t by `entry`: SCE_FORGE_CODEC_OK, or the refusal of a list
 * outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_repeat_unconditional_count_links_list_make(codec_repeat_unconditional_count_links_list_t *out, const sce_forge_walk_t *walk, const void *ctx, const codec_repeat_elem_source_t *entry) {
    size_t count = 0;
    for (const void *at = walk->begin(ctx); at != NULL; at = walk->next(ctx, at)) {
        ++count;
        if (!sce_forge_length_within_bound(count, 64)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
    }
    out->walk = walk;
    out->ctx = ctx;
    out->entry = entry;
    out->count = count;
    return SCE_FORGE_CODEC_OK;
}

/* A list of codec_repeat_unconditional_count_links_list_t that may be absent: absent where the gate leaves the
 * element out. */
SCE_OPTIONAL_DECLARE_NAMED(codec_repeat_unconditional_count_links_list_optional, codec_repeat_unconditional_count_links_list_t)

/* The `weights` element of codec_repeat_unconditional_count_t: a list of 0 to 64 entries of codec_repeat_elem_t,
 * walked where it is held, which outlives the list. A list is made by
 * codec_repeat_unconditional_count_weights_list_make, which walks it once, counts its entries and refuses one
 * outside the bound, so every list holds it (docs/adr/0081 §2) and the
 * encode over a source writes its `count` entries, refusing nothing of
 * the count. */
typedef struct {
    const sce_forge_walk_t *walk;
    const void *ctx;
    const codec_repeat_elem_source_t *entry;
    size_t count;
} codec_repeat_unconditional_count_weights_list_t;

/* Make `*out` the list `walk` presents over `ctx`, each entry a source of
 * codec_repeat_elem_t by `entry`: SCE_FORGE_CODEC_OK, or the refusal of a list
 * outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_repeat_unconditional_count_weights_list_make(codec_repeat_unconditional_count_weights_list_t *out, const sce_forge_walk_t *walk, const void *ctx, const codec_repeat_elem_source_t *entry) {
    size_t count = 0;
    for (const void *at = walk->begin(ctx); at != NULL; at = walk->next(ctx, at)) {
        ++count;
        if (!sce_forge_length_within_bound(count, 64)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
    }
    out->walk = walk;
    out->ctx = ctx;
    out->entry = entry;
    out->count = count;
    return SCE_FORGE_CODEC_OK;
}

/* A list of codec_repeat_unconditional_count_weights_list_t that may be absent: absent where the gate leaves the
 * element out. */
SCE_OPTIONAL_DECLARE_NAMED(codec_repeat_unconditional_count_weights_list_optional, codec_repeat_unconditional_count_weights_list_t)

/* The `links` and `weights` lists of the `options_h` group a source of
 * codec_repeat_unconditional_count_t presents, of one count (docs/adr/0065 §6 R5). A pair is made by
 * codec_repeat_unconditional_count_options_h_links_weights_make, which refuses two lists of different counts, so every pair
 * holds one count and the encode over a source writes it once, refusing
 * nothing of it. */
typedef struct {
    codec_repeat_unconditional_count_links_list_t first;
    codec_repeat_unconditional_count_weights_list_t second;
} codec_repeat_unconditional_count_options_h_links_weights_ref_t;

/* Make `*out` the pair of `first` and `second`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_INCONSISTENT_SOURCE where their counts differ, `*out`
 * then as it was. */
static inline sce_forge_codec_status_t codec_repeat_unconditional_count_options_h_links_weights_make(codec_repeat_unconditional_count_options_h_links_weights_ref_t *out, codec_repeat_unconditional_count_links_list_t first, codec_repeat_unconditional_count_weights_list_t second) {
    if (first.count != second.count) {
        return SCE_FORGE_CODEC_INCONSISTENT_SOURCE;
    }
    out->first = first;
    out->second = second;
    return SCE_FORGE_CODEC_OK;
}

/* The `options_h` group a source of codec_repeat_unconditional_count_t presents where `options.H` holds: the members present
 * then. */
typedef struct {
    codec_repeat_unconditional_count_options_h_links_weights_ref_t links_weights;
} codec_repeat_unconditional_count_options_h_h_ref_t;

/* The `options_h` group a source of codec_repeat_unconditional_count_t presents where `options.H` does not hold: the members present
 * then. */
typedef struct {
    codec_repeat_unconditional_count_links_list_t links;
} codec_repeat_unconditional_count_options_h_not_h_ref_t;

/* The `options_h` group a source of codec_repeat_unconditional_count_t presents: the arm the value holds, which `kind`
 * names, each the members present while the gates hold its values
 * (docs/adr/0065 §6 R4). */
typedef struct {
    codec_repeat_unconditional_count_options_h_kind_t kind;
    union {
        codec_repeat_unconditional_count_options_h_h_ref_t h;
        codec_repeat_unconditional_count_options_h_not_h_ref_t not_h;
    } arm;
} codec_repeat_unconditional_count_options_h_ref_t;

/* The elements a value of codec_repeat_unconditional_count_t presents, which its encode reads
 * (docs/adr/0081 §2): one function for each, handed the context the
 * table is passed with. A value of codec_repeat_unconditional_count_t is a source by the table
 * codec_repeat_unconditional_count_value_source() answers, its context the value; any other type
 * that presents the elements is one by a table of its own. The encode
 * derives every other element of the frame. */
typedef struct {
    uint8_t (*options)(const void *ctx);
    codec_repeat_unconditional_count_options_h_ref_t (*options_h)(const void *ctx);
} codec_repeat_unconditional_count_source_t;

/* A source of codec_repeat_unconditional_count_t: the table of its elements and the context the
 * table is handed, as a codec that holds one presents it to its encode. */
typedef struct {
    const codec_repeat_unconditional_count_source_t *table;
    const void *ctx;
} codec_repeat_unconditional_count_source_ref_t;

/* A source of codec_repeat_unconditional_count_t that may be absent. */
SCE_OPTIONAL_DECLARE_NAMED(codec_repeat_unconditional_count_source_ref_optional, codec_repeat_unconditional_count_source_ref_t)

/* The `options` of the codec_repeat_unconditional_count_t at `ctx`. */
static inline uint8_t codec_repeat_unconditional_count_field_options(const void *ctx) {
    return ((const codec_repeat_unconditional_count_t *)ctx)->options;
}

/* The first entry of the `links` of the `options_h` group of the
 * codec_repeat_unconditional_count_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_repeat_unconditional_count_walk_options_h_h_links_begin(const void *ctx) {
    const codec_repeat_unconditional_count_t *self = (const codec_repeat_unconditional_count_t *)ctx;
    return self->options_h.arm.h.links_weights.first.len > 0u ? (const void *)&self->options_h.arm.h.links_weights.first.data[0] : NULL;
}

/* The entry after `entry` of the `links` of the `options_h` group of
 * the codec_repeat_unconditional_count_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_repeat_unconditional_count_walk_options_h_h_links_next(const void *ctx, const void *entry) {
    const codec_repeat_unconditional_count_t *self = (const codec_repeat_unconditional_count_t *)ctx;
    const codec_repeat_elem_t *at = (const codec_repeat_elem_t *)entry + 1;
    return at < self->options_h.arm.h.links_weights.first.data + self->options_h.arm.h.links_weights.first.len ? (const void *)at : NULL;
}

/* The first entry of the `weights` of the `options_h` group of the
 * codec_repeat_unconditional_count_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_repeat_unconditional_count_walk_options_h_h_weights_begin(const void *ctx) {
    const codec_repeat_unconditional_count_t *self = (const codec_repeat_unconditional_count_t *)ctx;
    return self->options_h.arm.h.links_weights.second.len > 0u ? (const void *)&self->options_h.arm.h.links_weights.second.data[0] : NULL;
}

/* The entry after `entry` of the `weights` of the `options_h` group of
 * the codec_repeat_unconditional_count_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_repeat_unconditional_count_walk_options_h_h_weights_next(const void *ctx, const void *entry) {
    const codec_repeat_unconditional_count_t *self = (const codec_repeat_unconditional_count_t *)ctx;
    const codec_repeat_elem_t *at = (const codec_repeat_elem_t *)entry + 1;
    return at < self->options_h.arm.h.links_weights.second.data + self->options_h.arm.h.links_weights.second.len ? (const void *)at : NULL;
}

/* The first entry of the `links` of the `options_h` group of the
 * codec_repeat_unconditional_count_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_repeat_unconditional_count_walk_options_h_not_h_links_begin(const void *ctx) {
    const codec_repeat_unconditional_count_t *self = (const codec_repeat_unconditional_count_t *)ctx;
    return self->options_h.arm.not_h.links.len > 0u ? (const void *)&self->options_h.arm.not_h.links.data[0] : NULL;
}

/* The entry after `entry` of the `links` of the `options_h` group of
 * the codec_repeat_unconditional_count_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_repeat_unconditional_count_walk_options_h_not_h_links_next(const void *ctx, const void *entry) {
    const codec_repeat_unconditional_count_t *self = (const codec_repeat_unconditional_count_t *)ctx;
    const codec_repeat_elem_t *at = (const codec_repeat_elem_t *)entry + 1;
    return at < self->options_h.arm.not_h.links.data + self->options_h.arm.not_h.links.len ? (const void *)at : NULL;
}

/* The `options_h` group of the codec_repeat_unconditional_count_t at `ctx`, each member presented
 * where the value holds it. */
static inline codec_repeat_unconditional_count_options_h_ref_t codec_repeat_unconditional_count_field_options_h(const void *ctx) {
    static const sce_forge_walk_t codec_repeat_unconditional_count_walk_options_h_h_links_walk = {
        codec_repeat_unconditional_count_walk_options_h_h_links_begin,
        codec_repeat_unconditional_count_walk_options_h_h_links_next,
    };
    static const sce_forge_walk_t codec_repeat_unconditional_count_walk_options_h_h_weights_walk = {
        codec_repeat_unconditional_count_walk_options_h_h_weights_begin,
        codec_repeat_unconditional_count_walk_options_h_h_weights_next,
    };
    static const sce_forge_walk_t codec_repeat_unconditional_count_walk_options_h_not_h_links_walk = {
        codec_repeat_unconditional_count_walk_options_h_not_h_links_begin,
        codec_repeat_unconditional_count_walk_options_h_not_h_links_next,
    };
    const codec_repeat_unconditional_count_t *self = (const codec_repeat_unconditional_count_t *)ctx;
    codec_repeat_unconditional_count_options_h_ref_t ref;
    memset(&ref, 0, sizeof ref);
    ref.kind = self->options_h.kind;
    if (self->options_h.kind == CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_H) {
        ref.arm.h.links_weights.first.walk = &codec_repeat_unconditional_count_walk_options_h_h_links_walk;
        ref.arm.h.links_weights.first.ctx = ctx;
        ref.arm.h.links_weights.first.entry = codec_repeat_elem_value_source();
        ref.arm.h.links_weights.first.count = self->options_h.arm.h.links_weights.first.len;
        ref.arm.h.links_weights.second.walk = &codec_repeat_unconditional_count_walk_options_h_h_weights_walk;
        ref.arm.h.links_weights.second.ctx = ctx;
        ref.arm.h.links_weights.second.entry = codec_repeat_elem_value_source();
        ref.arm.h.links_weights.second.count = self->options_h.arm.h.links_weights.second.len;
    }
    if (self->options_h.kind == CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_NOT_H) {
        ref.arm.not_h.links.walk = &codec_repeat_unconditional_count_walk_options_h_not_h_links_walk;
        ref.arm.not_h.links.ctx = ctx;
        ref.arm.not_h.links.entry = codec_repeat_elem_value_source();
        ref.arm.not_h.links.count = self->options_h.arm.not_h.links.len;
    }
    return ref;
}

/* The table that presents a value of codec_repeat_unconditional_count_t as a source of it, its
 * context a `const codec_repeat_unconditional_count_t *`. One table for every value, in read-only
 * memory. */
static inline const codec_repeat_unconditional_count_source_t *codec_repeat_unconditional_count_value_source(void) {
    static const codec_repeat_unconditional_count_source_t table = {
        codec_repeat_unconditional_count_field_options,
        codec_repeat_unconditional_count_field_options_h,
    };
    return &table;
}

/* Write the source `src` presents over `ctx` into `w`, each element read
 * once and written where the codec's encode plan lays it out
 * (docs/adr/0081). It refuses no value: it returns SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW where `w` has no room left. */
static inline sce_forge_codec_status_t codec_repeat_unconditional_count_encode_source(const codec_repeat_unconditional_count_source_t *src, const void *ctx, sce_forge_writer_t *w) {
    const uint8_t _e_options = src->options(ctx);
    const codec_repeat_unconditional_count_options_h_ref_t _e_options_h = src->options_h(ctx);
    const codec_repeat_unconditional_count_links_list_optional_t _e_links = (_e_options_h.kind == CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_H ? codec_repeat_unconditional_count_links_list_optional_some(_e_options_h.arm.h.links_weights.first) : (_e_options_h.kind == CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_NOT_H ? codec_repeat_unconditional_count_links_list_optional_some(_e_options_h.arm.not_h.links) : codec_repeat_unconditional_count_links_list_optional_none()));
    const codec_repeat_unconditional_count_weights_list_optional_t _e_weights = (_e_options_h.kind == CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_H ? codec_repeat_unconditional_count_weights_list_optional_some(_e_options_h.arm.h.links_weights.second) : codec_repeat_unconditional_count_weights_list_optional_none());
    const uint8_t _d_links_len = (uint8_t)(_e_links.value.count);
    uint64_t _f_options = (uint64_t)_e_options;
    _f_options = (_f_options & ~0x1ull) | (uint64_t)(_e_weights.present);
    const uint8_t _c_options = (uint8_t)_f_options;
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _c_options));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _d_links_len));
    if (_e_links.present) {
        {
            const void *_at = _e_links.value.walk->begin(_e_links.value.ctx);
            for (size_t _i = 0; _i < _e_links.value.count && _at != NULL; ++_i) {
                SCE_FORGE_TRY_WRITE(codec_repeat_elem_encode_source(_e_links.value.entry, _at, w));
                _at = _e_links.value.walk->next(_e_links.value.ctx, _at);
            }
        }
    }
    if (_e_weights.present) {
        {
            const void *_at = _e_weights.value.walk->begin(_e_weights.value.ctx);
            for (size_t _i = 0; _i < _e_weights.value.count && _at != NULL; ++_i) {
                SCE_FORGE_TRY_WRITE(codec_repeat_elem_encode_source(_e_weights.value.entry, _at, w));
                _at = _e_weights.value.walk->next(_e_weights.value.ctx, _at);
            }
        }
    }
    return SCE_FORGE_CODEC_OK;
}

/* Whether `self` is a value of codec_repeat_unconditional_count_t: SCE_FORGE_CODEC_OK, or the
 * refusal of an array past the bound of its element's view or list or of a
 * text no UTF-8 holds, in it or in a body or an entry it holds
 * (docs/adr/0081 §2). */
static inline sce_forge_codec_status_t codec_repeat_unconditional_count_check_value(const codec_repeat_unconditional_count_t *self) {
    if (self->options_h.kind == CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_H) {
        if (!sce_forge_length_within_bound(self->options_h.arm.h.links_weights.first.len, 64)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        for (size_t _i = 0; _i < self->options_h.arm.h.links_weights.first.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_repeat_elem_check_value(&self->options_h.arm.h.links_weights.first.data[_i]));
        }
        if (!sce_forge_length_within_bound(self->options_h.arm.h.links_weights.second.len, 64)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        for (size_t _i = 0; _i < self->options_h.arm.h.links_weights.second.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_repeat_elem_check_value(&self->options_h.arm.h.links_weights.second.data[_i]));
        }
        if (self->options_h.arm.h.links_weights.first.len != self->options_h.arm.h.links_weights.second.len) {
            return SCE_FORGE_CODEC_INCONSISTENT_SOURCE;
        }
    }
    if (self->options_h.kind == CODEC_REPEAT_UNCONDITIONAL_COUNT_OPTIONS_H_NOT_H) {
        if (!sce_forge_length_within_bound(self->options_h.arm.not_h.links.len, 64)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        for (size_t _i = 0; _i < self->options_h.arm.not_h.links.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_repeat_elem_check_value(&self->options_h.arm.not_h.links.data[_i]));
        }
    }
    return SCE_FORGE_CODEC_OK;
}

/* RFC §synth-5-B encode-side primary: write `*self` into the caller-
 * owned `*w` writer. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when the writer ran out of capacity.
 * Callers either pre-reserve CODEC_REPEAT_UNCONDITIONAL_COUNT_MAX_BYTES bytes and use
 * `codec_repeat_unconditional_count_encode_to_buf` (below), or run the writer themselves
 * for coalesced-send paths. It takes the flag inputs the value does not
 * say: a codec printed from its plan reads the others off the value
 * (docs/adr/0065 §6 R4a), and any other takes every input. */
static inline sce_forge_codec_status_t codec_repeat_unconditional_count_encode(const codec_repeat_unconditional_count_t *self, sce_forge_writer_t *w) {
    /* The value within its bounds before the first byte (docs/adr/0081 §2). */
    SCE_FORGE_TRY_WRITE(codec_repeat_unconditional_count_check_value(self));
    return codec_repeat_unconditional_count_encode_source(codec_repeat_unconditional_count_value_source(), self, w);
}

/* Heap-free convenience facade: wrap the caller-owned `buf` + `cap`
 * in a writer, run the primary encode, and report the resulting byte
 * count via `*out_len`. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when `cap < CODEC_REPEAT_UNCONDITIONAL_COUNT_MAX_BYTES`
 * was insufficient for this codec's wire bytes. Worst-case bound is
 * `CODEC_REPEAT_UNCONDITIONAL_COUNT_MAX_BYTES` — callers sizing `buf` accordingly never
 * see overflow. */
static inline sce_forge_codec_status_t codec_repeat_unconditional_count_encode_to_buf(const codec_repeat_unconditional_count_t *self, uint8_t *buf, size_t cap, size_t *out_len) {
    sce_forge_writer_t _w = sce_forge_writer_init_buf(buf, cap);
    sce_forge_codec_status_t _st = codec_repeat_unconditional_count_encode(self, &_w);
    *out_len = _w.pos;
    return _st;
}

/* RFC §synth-5-B flags primitive: per-bit-range accessors over
 * the carrier field. Single-bit (width=1) reads as bool; multi-bit
 * (width>=2) reads as the smallest unsigned C11 integer type that fits
 * (uint8_t / uint16_t / uint32_t / uint64_t). Setters mask + shift on
 * the way in so out-of-range callers can't corrupt sibling bits. The
 * accessor name is `<struct_snake>_<flag_name>` so multiple codecs
 * carrying same-named flags coexist in a single translation unit. Wire
 * layout is unchanged — the carrier still occupies its declared bytes. */
static inline bool codec_repeat_unconditional_count_h(const codec_repeat_unconditional_count_t *self) {
    return (self->options & 0x01) != 0;
}

static inline void codec_repeat_unconditional_count_set_h(codec_repeat_unconditional_count_t *self, bool v) {
    if (v) {
        self->options = (uint8_t)(self->options | 0x01);
    } else {
        self->options = (uint8_t)(self->options & (uint8_t)(~(uint8_t)0x01));
    }
}

#endif  /* SCE_C_GENERATED_CODEC_REPEAT_UNCONDITIONAL_COUNT_H */
