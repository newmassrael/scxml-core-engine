// SCE-MAP: codec_fixed:17 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CODEC_FIXED_H
#define SCE_C_GENERATED_CODEC_FIXED_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#include "sce/c/forge/codec.h"
#include "sce/c/forge/optional.h"  /* a source of the codec that may be absent, docs/adr/0081 */

#define CODEC_FIXED_MIN_BYTES 3
#define CODEC_FIXED_MAX_BYTES 5

typedef struct {
    uint8_t header;
    uint8_t payload;
} codec_fixed_t;

/* RFC variant-default-uniformity (C11): designated-initializer
 * macro carrying the codec's wire-MID-baked defaults. C has no Default
 * trait — round-trip safety (`codec_fixed_t x = CODEC_FIXED_DEFAULT_INIT;
 * codec_fixed_t_encode(&x)` decodes back to the same arm)
 * requires using this macro rather than the zero-initializer `{0}`,
 * which would leave the dispatch tag at zero and (for variant codecs)
 * land in the catch-all arm or a mismatched union slot. Unspecified
 * fields zero-initialize per C11 §6.7.9 ¶21, so the macro names only
 * the wire-MID-bearing members. */
#define CODEC_FIXED_DEFAULT_INIT { \
    .header = 0x14u, \
}

/* Decode the next frame from `cursor`. Returns SCE_FORGE_CODEC_OK on
 * success and advances `cursor`; returns SCE_FORGE_CODEC_NEED_MORE_BYTES
 * (without advancing) when the cursor's tail is shorter than the
 * declared minimum frame (RFC §synth-5-B). VLE codecs may also
 * return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW. */
static inline sce_forge_codec_status_t codec_fixed_decode(sce_forge_cursor_t *cursor, codec_fixed_t *out) {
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
        out->header = raw[0];
        if (!sce_forge_cursor_advance(cursor, 1)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    if ((out->header & 0x1F) != 0x14) return SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH;
    uint16_t _d_version;
    {
        sce_forge_codec_status_t _vle_st = sce_forge_cursor_read_vle_u16(cursor, &_d_version);
        if (_vle_st != SCE_FORGE_CODEC_OK) return _vle_st;
    }
    if (_d_version != 0x12C) return SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH;
    {
        const uint8_t *raw = sce_forge_cursor_peek(cursor, 1);
        if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        out->payload = raw[0];
        if (!sce_forge_cursor_advance(cursor, 1)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    return SCE_FORGE_CODEC_OK;
}

/* The elements a value of codec_fixed_t presents, which its encode reads
 * (docs/adr/0081 §2): one function for each, handed the context the
 * table is passed with. A value of codec_fixed_t is a source by the table
 * codec_fixed_value_source() answers, its context the value; any other type
 * that presents the elements is one by a table of its own. The encode
 * derives every other element of the frame. */
typedef struct {
    uint8_t (*header)(const void *ctx);
    uint8_t (*payload)(const void *ctx);
} codec_fixed_source_t;

/* A source of codec_fixed_t: the table of its elements and the context the
 * table is handed, as a codec that holds one presents it to its encode. */
typedef struct {
    const codec_fixed_source_t *table;
    const void *ctx;
} codec_fixed_source_ref_t;

/* A source of codec_fixed_t that may be absent. */
SCE_OPTIONAL_DECLARE_NAMED(codec_fixed_source_ref_optional, codec_fixed_source_ref_t)

/* The `header` of the codec_fixed_t at `ctx`. */
static inline uint8_t codec_fixed_value_header(const void *ctx) {
    return ((const codec_fixed_t *)ctx)->header;
}

/* The `payload` of the codec_fixed_t at `ctx`. */
static inline uint8_t codec_fixed_value_payload(const void *ctx) {
    return ((const codec_fixed_t *)ctx)->payload;
}

/* The table that presents a value of codec_fixed_t as a source of it, its
 * context a `const codec_fixed_t *`. One table for every value, in read-only
 * memory. */
static inline const codec_fixed_source_t *codec_fixed_value_source(void) {
    static const codec_fixed_source_t table = {
        codec_fixed_value_header,
        codec_fixed_value_payload,
    };
    return &table;
}

/* One-bit flags of codec_fixed_t a parent may set in place of the ones a value
 * presents, such as the flag a chain whose entries are codec_fixed_t ends them
 * on, which the chain derives from where each entry stands. A flag absent
 * here is the value's own. */
typedef struct {
    /* The `ack` flag of `header`, where a parent sets it. */
    sce_optional_bool_t header_ack;
} codec_fixed_overrides_t;

/* The overrides that set no flag. */
static inline codec_fixed_overrides_t codec_fixed_overrides_none(void) {
    codec_fixed_overrides_t none;
    none.header_ack = sce_optional_bool_none();
    return none;
}

/* Write the source `src` presents over `ctx` into `w`, each element read
 * once and written where the codec's encode plan lays it out
 * (docs/adr/0081). It refuses no value: it returns SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW where `w` has no room left. */
static inline sce_forge_codec_status_t codec_fixed_encode_source_overriding(const codec_fixed_source_t *src, const void *ctx, sce_forge_writer_t *w, codec_fixed_overrides_t overrides) {
    const uint8_t _e_header = src->header(ctx);
    const uint8_t _e_payload = src->payload(ctx);
    const uint16_t _d_version = 0x12C;
    uint64_t _f_header = (uint64_t)_e_header;
    _f_header = (_f_header & ~0x1ull) | 0x0ull;
    _f_header = (_f_header & ~0x1Eull) | (0xAull << 1);
    if (overrides.header_ack.present) {
        _f_header = (_f_header & ~0x20ull) | ((uint64_t)overrides.header_ack.value << 5);
    }
    const uint8_t _c_header = (uint8_t)_f_header;
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _c_header));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_vle_u16(w, (uint16_t)(_d_version)));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _e_payload));
    return SCE_FORGE_CODEC_OK;
}

/* codec_fixed_encode_source_overriding with no flag set in place of the
 * value's: the encode every caller but a parent that sets one calls. */
static inline sce_forge_codec_status_t codec_fixed_encode_source(const codec_fixed_source_t *src, const void *ctx, sce_forge_writer_t *w) {
    return codec_fixed_encode_source_overriding(src, ctx, w, codec_fixed_overrides_none());
}

/* Whether `self` is a value of codec_fixed_t: SCE_FORGE_CODEC_OK, or the
 * refusal of an array past the bound of its element's view or list or of a
 * text no UTF-8 holds, in it or in a body or an entry it holds
 * (docs/adr/0081 §2). */
static inline sce_forge_codec_status_t codec_fixed_check_value(const codec_fixed_t *self) {
    (void)self;
    return SCE_FORGE_CODEC_OK;
}

/* RFC §synth-5-B encode-side primary: write `*self` into the caller-
 * owned `*w` writer. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when the writer ran out of capacity.
 * Callers either pre-reserve CODEC_FIXED_MAX_BYTES bytes and use
 * `codec_fixed_encode_to_buf` (below), or run the writer themselves
 * for coalesced-send paths. It takes the flag inputs the value does not
 * say: a codec printed from its plan reads the others off the value
 * (docs/adr/0065 §6 R4a), and any other takes every input. */
static inline sce_forge_codec_status_t codec_fixed_encode(const codec_fixed_t *self, sce_forge_writer_t *w) {
    /* The value within its bounds before the first byte (docs/adr/0081 §2). */
    SCE_FORGE_TRY_WRITE(codec_fixed_check_value(self));
    return codec_fixed_encode_source(codec_fixed_value_source(), self, w);
}

/* Heap-free convenience facade: wrap the caller-owned `buf` + `cap`
 * in a writer, run the primary encode, and report the resulting byte
 * count via `*out_len`. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when `cap < CODEC_FIXED_MAX_BYTES`
 * was insufficient for this codec's wire bytes. Worst-case bound is
 * `CODEC_FIXED_MAX_BYTES` — callers sizing `buf` accordingly never
 * see overflow. */
static inline sce_forge_codec_status_t codec_fixed_encode_to_buf(const codec_fixed_t *self, uint8_t *buf, size_t cap, size_t *out_len) {
    sce_forge_writer_t _w = sce_forge_writer_init_buf(buf, cap);
    sce_forge_codec_status_t _st = codec_fixed_encode(self, &_w);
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
static inline bool codec_fixed_ack(const codec_fixed_t *self) {
    return (self->header & 0x20) != 0;
}

static inline void codec_fixed_set_ack(codec_fixed_t *self, bool v) {
    if (v) {
        self->header = (uint8_t)(self->header | 0x20);
    } else {
        self->header = (uint8_t)(self->header & (uint8_t)(~(uint8_t)0x20));
    }
}

#endif  /* SCE_C_GENERATED_CODEC_FIXED_H */
