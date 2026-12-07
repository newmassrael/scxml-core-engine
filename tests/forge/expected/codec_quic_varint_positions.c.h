// SCE-MAP: codec_quic_varint_positions:22 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_FORGE_CODEC_QUIC_VARINT_POSITIONS_H
#define SCE_FORGE_CODEC_QUIC_VARINT_POSITIONS_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/text.h"

#include "sce/forge/codec.h"
#include "sce/forge/optional.h"  /* a source of the codec that may be absent, docs/adr/0081 */
#include "codec_repeat_elem.h"
#include "codec_variant_session_open.h"
#include "codec_variant_session_close.h"

#define CODEC_QUIC_VARINT_POSITIONS_MIN_BYTES 0
#define CODEC_QUIC_VARINT_POSITIONS_MAX_BYTES 132

/* RFC §synth-5-B variant primitive: tagged-union body for the codec's
 * tag-field suffix. `kind` discriminates the active arm; `default_tag`
 * preserves the runtime tag value when the default arm fires; the inner
 * union holds one body slot per arm (per-arm fields keep the template
 * straight when two arms share a body type). */
typedef enum {
    CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_OPEN,
    CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_CLOSE,
    CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_DEFAULT,
} codec_quic_varint_positions_body_kind_t;

typedef struct {
    codec_quic_varint_positions_body_kind_t kind;
    uint32_t default_tag;  /* valid only when kind == ..._DEFAULT */
    union {
        codec_variant_session_open_t codec_variant_session_open;
        codec_variant_session_close_t codec_variant_session_close;
        codec_variant_session_close_t default_body;
    } arm;
} codec_quic_varint_positions_variant_t;

typedef struct {
    uint64_t offset;
    /* variable-length payload (sce:bit-size="length-ref", sce:max-size="100") */
    uint8_t payload[100];
    size_t  payload_len;
    /* RFC §synth-5-B B2 repeat: fixed array of codec_repeat_elem_t elements (max 4) */
    codec_repeat_elem_t items[4];
    size_t  items_len;
    /* RFC §synth-5-B embed: nested codec_repeat_elem_t struct (no length prefix on the wire) */
    codec_repeat_elem_t inner;
    codec_quic_varint_positions_variant_t body;
} codec_quic_varint_positions_t;

/* RFC variant-default-uniformity (C11): designated-initializer
 * macro carrying the codec's wire-MID-baked defaults. C has no Default
 * trait — round-trip safety (`codec_quic_varint_positions_t x = CODEC_QUIC_VARINT_POSITIONS_DEFAULT_INIT;
 * codec_quic_varint_positions_t_encode(&x)` decodes back to the same arm)
 * requires using this macro rather than the zero-initializer `{0}`,
 * which would leave the dispatch tag at zero and (for variant codecs)
 * land in the catch-all arm or a mismatched union slot. Unspecified
 * fields zero-initialize per C11 §6.7.9 ¶21, so the macro names only
 * the wire-MID-bearing members. */
#define CODEC_QUIC_VARINT_POSITIONS_DEFAULT_INIT { \
    .body = { \
        .kind = CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_CLOSE, \
        .arm = { .codec_variant_session_close = CODEC_VARIANT_SESSION_CLOSE_DEFAULT_INIT } \
    }, \
}

/* Decode the next frame from `cursor`. Returns SCE_FORGE_CODEC_OK on
 * success and advances `cursor`; returns SCE_FORGE_CODEC_NEED_MORE_BYTES
 * (without advancing) when the cursor's tail is shorter than the
 * declared minimum frame (RFC §synth-5-B). VLE codecs may also
 * return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW. */
static inline sce_forge_codec_status_t codec_quic_varint_positions_decode(sce_forge_cursor_t *cursor, codec_quic_varint_positions_t *out) {
    /* RFC §synth-5-B peek-byte / streaming-prefix:
     * streaming prefix decode (variable-length fields supported via
     * per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
     * mode additionally peeks the cursor's next byte for variant tag
     * without advancing — arm body decoder reads it as own header. */
    uint64_t offset;
    {
        sce_forge_codec_status_t _vle_st = sce_forge_cursor_read_quic_varint_u64(cursor, &offset);
        if (_vle_st != SCE_FORGE_CODEC_OK) return _vle_st;
    }
    out->offset = offset;
    uint16_t _d_payload_len;
    {
        sce_forge_codec_status_t _vle_st = sce_forge_cursor_read_quic_varint_u16(cursor, &_d_payload_len);
        if (_vle_st != SCE_FORGE_CODEC_OK) return _vle_st;
    }
    {
        if (_d_payload_len > 100) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        size_t _n = (size_t)_d_payload_len;
        const uint8_t *raw = sce_forge_cursor_peek(cursor, _n);
        if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        memcpy(out->payload, raw, _n);
        out->payload_len = _n;
        if (!sce_forge_cursor_advance(cursor, _n)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    uint8_t _d_count;
    {
        sce_forge_codec_status_t _vle_st = sce_forge_cursor_read_quic_varint_u8(cursor, &_d_count);
        if (_vle_st != SCE_FORGE_CODEC_OK) return _vle_st;
    }
    {
        if (_d_count > 4) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        size_t _n = (size_t)_d_count;
        for (size_t _i = 0; _i < _n; ++_i) {
            sce_forge_codec_status_t _st = codec_repeat_elem_decode(cursor, &out->items[_i]);
            if (_st != SCE_FORGE_CODEC_OK) return _st;
        }
        out->items_len = _n;
    }
    uint32_t _d_inner_len;
    {
        sce_forge_codec_status_t _vle_st = sce_forge_cursor_read_quic_varint_u32(cursor, &_d_inner_len);
        if (_vle_st != SCE_FORGE_CODEC_OK) return _vle_st;
    }
    {
        size_t _len = (size_t)(_d_inner_len);
        const uint8_t *_raw = sce_forge_cursor_peek(cursor, _len);
        if (_raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        sce_forge_cursor_t _inner = sce_forge_cursor_init(_raw, _len);
        sce_forge_codec_status_t _st = codec_repeat_elem_decode(&_inner, &out->inner);
        if (_st != SCE_FORGE_CODEC_OK) return _st;
        if (!sce_forge_cursor_advance(cursor, _len)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    uint32_t _d_kind;
    {
        sce_forge_codec_status_t _vle_st = sce_forge_cursor_read_quic_varint_u32(cursor, &_d_kind);
        if (_vle_st != SCE_FORGE_CODEC_OK) return _vle_st;
    }
    /* Dispatch on the tag field; each arm decodes its body codec from
     * the cursor. The default arm (when declared) carries the runtime
     * tag value so encode can round-trip it back onto the wire. */
    out->body.default_tag = 0;
    sce_forge_codec_status_t _arm_st;
    switch (_d_kind) {
        case 1:
            out->body.kind = CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_OPEN;
            _arm_st = codec_variant_session_open_decode(cursor, &out->body.arm.codec_variant_session_open);
            if (_arm_st != SCE_FORGE_CODEC_OK) return _arm_st;
            break;
        case 16384:
            out->body.kind = CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_CLOSE;
            _arm_st = codec_variant_session_close_decode(cursor, &out->body.arm.codec_variant_session_close);
            if (_arm_st != SCE_FORGE_CODEC_OK) return _arm_st;
            break;
        default:
            out->body.kind = CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_DEFAULT;
            out->body.default_tag = _d_kind;
            _arm_st = codec_variant_session_close_decode(cursor, &out->body.arm.default_body);
            if (_arm_st != SCE_FORGE_CODEC_OK) return _arm_st;
            break;
    }
    return SCE_FORGE_CODEC_OK;
}

/* The `payload` element of codec_quic_varint_positions_t: a byte string of 0 to 100 bytes, viewed where it
 * is held, which outlives the view. A view is made by codec_quic_varint_positions_payload_bytes_make, which
 * refuses one outside the bound, so every view holds it (docs/adr/0081 §2)
 * and the encode over a source writes it whole, refusing nothing of it. */
typedef struct {
    const uint8_t *data;
    size_t len;
} codec_quic_varint_positions_payload_bytes_t;

/* Make `*out` a view of the `len` bytes at `data`: SCE_FORGE_CODEC_OK, or
 * the refusal of a byte string outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_quic_varint_positions_payload_bytes_make(codec_quic_varint_positions_payload_bytes_t *out, const uint8_t *data, size_t len) {
    if (!sce_forge_length_within_bound(len, 100)) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    out->data = data;
    out->len = len;
    return SCE_FORGE_CODEC_OK;
}

/* The `items` element of codec_quic_varint_positions_t: a list of 0 to 4 entries of codec_repeat_elem_t,
 * walked where it is held, which outlives the list. A list is made by
 * codec_quic_varint_positions_items_list_make, which walks it once, counts its entries and refuses one
 * outside the bound, so every list holds it (docs/adr/0081 §2) and the
 * encode over a source writes its `count` entries, refusing nothing of
 * the count. */
typedef struct {
    const sce_forge_walk_t *walk;
    const void *ctx;
    const codec_repeat_elem_source_t *entry;
    size_t count;
} codec_quic_varint_positions_items_list_t;

/* Make `*out` the list `walk` presents over `ctx`, each entry a source of
 * codec_repeat_elem_t by `entry`: SCE_FORGE_CODEC_OK, or the refusal of a list
 * outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_quic_varint_positions_items_list_make(codec_quic_varint_positions_items_list_t *out, const sce_forge_walk_t *walk, const void *ctx, const codec_repeat_elem_source_t *entry) {
    size_t count = 0;
    for (const void *at = walk->begin(ctx); at != NULL; at = walk->next(ctx, at)) {
        ++count;
        if (!sce_forge_length_within_bound(count, 4)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
    }
    out->walk = walk;
    out->ctx = ctx;
    out->entry = entry;
    out->count = count;
    return SCE_FORGE_CODEC_OK;
}

/* The arm of the variant a source of codec_quic_varint_positions_t presents (docs/adr/0081
 * §2): which arm it is, the tag the catch-all holds, and the arm's body,
 * a source of the arm's codec in the member `kind` names. */
typedef struct {
    codec_quic_varint_positions_body_kind_t kind;
    uint32_t default_tag;  /* the catch-all's */
    union {
        codec_variant_session_open_source_ref_t codec_variant_session_open;
        codec_variant_session_close_source_ref_t codec_variant_session_close;
        codec_variant_session_close_source_ref_t default_body;
    } arm;
} codec_quic_varint_positions_body_ref_t;

/* The elements a value of codec_quic_varint_positions_t presents, which its encode reads
 * (docs/adr/0081 §2): one function for each, handed the context the
 * table is passed with. A value of codec_quic_varint_positions_t is a source by the table
 * codec_quic_varint_positions_value_source() answers, its context the value; any other type
 * that presents the elements is one by a table of its own. The encode
 * derives every other element of the frame. */
typedef struct {
    uint64_t (*offset)(const void *ctx);
    codec_quic_varint_positions_payload_bytes_t (*payload)(const void *ctx);
    codec_quic_varint_positions_items_list_t (*items)(const void *ctx);
    codec_repeat_elem_source_ref_t (*inner)(const void *ctx);
    codec_quic_varint_positions_body_ref_t (*body)(const void *ctx);
} codec_quic_varint_positions_source_t;

/* A source of codec_quic_varint_positions_t: the table of its elements and the context the
 * table is handed, as a codec that holds one presents it to its encode. */
typedef struct {
    const codec_quic_varint_positions_source_t *table;
    const void *ctx;
} codec_quic_varint_positions_source_ref_t;

/* A source of codec_quic_varint_positions_t that may be absent. */
SCE_OPTIONAL_DECLARE_NAMED(codec_quic_varint_positions_source_ref_optional, codec_quic_varint_positions_source_ref_t)

/* The `offset` of the codec_quic_varint_positions_t at `ctx`. */
static inline uint64_t codec_quic_varint_positions_value_offset(const void *ctx) {
    return ((const codec_quic_varint_positions_t *)ctx)->offset;
}

/* The `payload` of the codec_quic_varint_positions_t at `ctx`. */
static inline codec_quic_varint_positions_payload_bytes_t codec_quic_varint_positions_value_payload(const void *ctx) {
    const codec_quic_varint_positions_t *self = (const codec_quic_varint_positions_t *)ctx;
    codec_quic_varint_positions_payload_bytes_t view;
    view.data = self->payload;
    view.len = self->payload_len;
    return view;
}

/* The first entry of the `items` of the codec_quic_varint_positions_t at `ctx`, or NULL where
 * it holds none. */
static inline const void *codec_quic_varint_positions_value_items_begin(const void *ctx) {
    const codec_quic_varint_positions_t *self = (const codec_quic_varint_positions_t *)ctx;
    return self->items_len > 0u ? (const void *)&self->items[0] : NULL;
}

/* The entry after `entry` of the `items` of the codec_quic_varint_positions_t at `ctx`, or
 * NULL where `entry` is its last. */
static inline const void *codec_quic_varint_positions_value_items_next(const void *ctx, const void *entry) {
    const codec_quic_varint_positions_t *self = (const codec_quic_varint_positions_t *)ctx;
    const codec_repeat_elem_t *at = (const codec_repeat_elem_t *)entry + 1;
    return at < self->items + self->items_len ? (const void *)at : NULL;
}

/* The `items` of the codec_quic_varint_positions_t at `ctx`. */
static inline codec_quic_varint_positions_items_list_t codec_quic_varint_positions_value_items(const void *ctx) {
    static const sce_forge_walk_t walk = {
        codec_quic_varint_positions_value_items_begin,
        codec_quic_varint_positions_value_items_next,
    };
    const codec_quic_varint_positions_t *self = (const codec_quic_varint_positions_t *)ctx;
    codec_quic_varint_positions_items_list_t list;
    list.walk = &walk;
    list.ctx = ctx;
    list.entry = codec_repeat_elem_value_source();
    list.count = self->items_len;
    return list;
}

/* The `inner` of the codec_quic_varint_positions_t at `ctx`. */
static inline codec_repeat_elem_source_ref_t codec_quic_varint_positions_value_inner(const void *ctx) {
    const codec_quic_varint_positions_t *self = (const codec_quic_varint_positions_t *)ctx;
    codec_repeat_elem_source_ref_t body;
    body.table = codec_repeat_elem_value_source();
    body.ctx = &self->inner;
    return body;
}

/* The arm of the variant of the codec_quic_varint_positions_t at `ctx`: its kind, the tag the
 * catch-all holds, and its body as a source of the arm's codec. */
static inline codec_quic_varint_positions_body_ref_t codec_quic_varint_positions_value_body(const void *ctx) {
    const codec_quic_varint_positions_t *self = (const codec_quic_varint_positions_t *)ctx;
    codec_quic_varint_positions_body_ref_t ref;
    memset(&ref, 0, sizeof ref);
    ref.kind = self->body.kind;
    ref.default_tag = self->body.default_tag;
    switch (self->body.kind) {
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_OPEN:
            ref.arm.codec_variant_session_open.table = codec_variant_session_open_value_source();
            ref.arm.codec_variant_session_open.ctx = &self->body.arm.codec_variant_session_open;
            break;
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_CLOSE:
            ref.arm.codec_variant_session_close.table = codec_variant_session_close_value_source();
            ref.arm.codec_variant_session_close.ctx = &self->body.arm.codec_variant_session_close;
            break;
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_DEFAULT:
            ref.arm.default_body.table = codec_variant_session_close_value_source();
            ref.arm.default_body.ctx = &self->body.arm.default_body;
            break;
        default:
            break;
    }
    return ref;
}

/* The table that presents a value of codec_quic_varint_positions_t as a source of it, its
 * context a `const codec_quic_varint_positions_t *`. One table for every value, in read-only
 * memory. */
static inline const codec_quic_varint_positions_source_t *codec_quic_varint_positions_value_source(void) {
    static const codec_quic_varint_positions_source_t table = {
        codec_quic_varint_positions_value_offset,
        codec_quic_varint_positions_value_payload,
        codec_quic_varint_positions_value_items,
        codec_quic_varint_positions_value_inner,
        codec_quic_varint_positions_value_body,
    };
    return &table;
}

/* Write the source `src` presents over `ctx` into `w`, each element read
 * once and written where the codec's encode plan lays it out
 * (docs/adr/0081). A value the encoding cannot carry is refused by the
 * status that names why before the first byte is written (docs/adr/0065
 * §2); any other returns SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW where `w` has no room left. */
static inline sce_forge_codec_status_t codec_quic_varint_positions_encode_source(const codec_quic_varint_positions_source_t *src, const void *ctx, sce_forge_writer_t *w) {
    const uint64_t _e_offset = src->offset(ctx);
    const codec_quic_varint_positions_payload_bytes_t _e_payload = src->payload(ctx);
    const codec_quic_varint_positions_items_list_t _e_items = src->items(ctx);
    const codec_repeat_elem_source_ref_t _e_inner = src->inner(ctx);
    const codec_quic_varint_positions_body_ref_t _e_body = src->body(ctx);
    const uint16_t _d_payload_len = (uint16_t)(_e_payload.len);
    const uint8_t _d_count = (uint8_t)(_e_items.count);
    uint64_t _t_body = 0;
    switch (_e_body.kind) {
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_OPEN:
            _t_body = 0x1ull;
            break;
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_CLOSE:
            _t_body = 0x4000ull;
            break;
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_DEFAULT:
            _t_body = (uint64_t)_e_body.default_tag;
            break;
        default:
            break;
    }
    const uint32_t _d_kind = (uint32_t)_t_body;
    sce_forge_writer_t _k_inner = sce_forge_writer_init_counting();
    SCE_FORGE_TRY_WRITE(codec_repeat_elem_encode_source(_e_inner.table, _e_inner.ctx, &_k_inner));
    if (!sce_forge_length_within_bound((size_t)(sce_forge_writer_position(&_k_inner)), 4294967295)) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    const uint32_t _d_inner_len = (uint32_t)(sce_forge_writer_position(&_k_inner));
    if (_e_offset > 0x3FFFFFFFFFFFFFFFull) {
        return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW;
    }
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_quic_varint_u64(w, (uint64_t)(_e_offset)));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_quic_varint_u16(w, (uint16_t)(_d_payload_len)));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_bytes(w, _e_payload.data, _e_payload.len));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_quic_varint_u8(w, (uint8_t)(_d_count)));
    {
        const void *_at = _e_items.walk->begin(_e_items.ctx);
        for (size_t _i = 0; _i < _e_items.count && _at != NULL; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_repeat_elem_encode_source(_e_items.entry, _at, w));
            _at = _e_items.walk->next(_e_items.ctx, _at);
        }
    }
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_quic_varint_u32(w, (uint32_t)(_d_inner_len)));
    SCE_FORGE_TRY_WRITE(codec_repeat_elem_encode_source(_e_inner.table, _e_inner.ctx, w));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_quic_varint_u32(w, (uint32_t)(_d_kind)));
    switch (_e_body.kind) {
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_OPEN:
            SCE_FORGE_TRY_WRITE(codec_variant_session_open_encode_source(_e_body.arm.codec_variant_session_open.table, _e_body.arm.codec_variant_session_open.ctx, w));
            break;
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_CLOSE:
            SCE_FORGE_TRY_WRITE(codec_variant_session_close_encode_source(_e_body.arm.codec_variant_session_close.table, _e_body.arm.codec_variant_session_close.ctx, w));
            break;
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_DEFAULT:
            SCE_FORGE_TRY_WRITE(codec_variant_session_close_encode_source(_e_body.arm.default_body.table, _e_body.arm.default_body.ctx, w));
            break;
        default:
            break;
    }
    return SCE_FORGE_CODEC_OK;
}

/* Whether `self` is a value of codec_quic_varint_positions_t: SCE_FORGE_CODEC_OK, or the
 * refusal of an array past the bound of its element's view or list or of a
 * text no UTF-8 holds, in it or in a body or an entry it holds
 * (docs/adr/0081 §2). */
static inline sce_forge_codec_status_t codec_quic_varint_positions_check_value(const codec_quic_varint_positions_t *self) {
    if (!sce_forge_length_within_bound(self->payload_len, 100)) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    if (!sce_forge_length_within_bound(self->items_len, 4)) {
        return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
    }
    for (size_t _i = 0; _i < self->items_len; ++_i) {
        SCE_FORGE_TRY_WRITE(codec_repeat_elem_check_value(&self->items[_i]));
    }
    SCE_FORGE_TRY_WRITE(codec_repeat_elem_check_value(&self->inner));
    switch (self->body.kind) {
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_OPEN:
            SCE_FORGE_TRY_WRITE(codec_variant_session_open_check_value(&self->body.arm.codec_variant_session_open));
            break;
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_CODEC_VARIANT_SESSION_CLOSE:
            SCE_FORGE_TRY_WRITE(codec_variant_session_close_check_value(&self->body.arm.codec_variant_session_close));
            break;
        case CODEC_QUIC_VARINT_POSITIONS_BODY_KIND_DEFAULT:
            SCE_FORGE_TRY_WRITE(codec_variant_session_close_check_value(&self->body.arm.default_body));
            break;
        default:
            break;
    }
    return SCE_FORGE_CODEC_OK;
}

/* RFC §synth-5-B encode-side primary: write `*self` into the caller-
 * owned `*w` writer. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when the writer ran out of capacity.
 * Callers either pre-reserve CODEC_QUIC_VARINT_POSITIONS_MAX_BYTES bytes and use
 * `codec_quic_varint_positions_encode_to_buf` (below), or run the writer themselves
 * for coalesced-send paths. It takes the flag inputs the value does not
 * say: a codec printed from its plan reads the others off the value
 * (docs/adr/0065 §6 R4a), and any other takes every input. */
static inline sce_forge_codec_status_t codec_quic_varint_positions_encode(const codec_quic_varint_positions_t *self, sce_forge_writer_t *w) {
    /* The value within its bounds before the first byte (docs/adr/0081 §2). */
    SCE_FORGE_TRY_WRITE(codec_quic_varint_positions_check_value(self));
    return codec_quic_varint_positions_encode_source(codec_quic_varint_positions_value_source(), self, w);
}

/* Heap-free convenience facade: wrap the caller-owned `buf` + `cap`
 * in a writer, run the primary encode, and report the resulting byte
 * count via `*out_len`. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when `cap < CODEC_QUIC_VARINT_POSITIONS_MAX_BYTES`
 * was insufficient for this codec's wire bytes. Worst-case bound is
 * `CODEC_QUIC_VARINT_POSITIONS_MAX_BYTES` — callers sizing `buf` accordingly never
 * see overflow. */
static inline sce_forge_codec_status_t codec_quic_varint_positions_encode_to_buf(const codec_quic_varint_positions_t *self, uint8_t *buf, size_t cap, size_t *out_len) {
    sce_forge_writer_t _w = sce_forge_writer_init_buf(buf, cap);
    sce_forge_codec_status_t _st = codec_quic_varint_positions_encode(self, &_w);
    *out_len = _w.pos;
    return _st;
}

#endif  /* SCE_FORGE_CODEC_QUIC_VARINT_POSITIONS_H */
