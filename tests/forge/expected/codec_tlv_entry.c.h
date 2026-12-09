// SCE-MAP: codec_tlv_entry:10 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CODEC_TLV_ENTRY_H
#define SCE_C_GENERATED_CODEC_TLV_ENTRY_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/text.h"

#include "sce/c/forge/codec.h"
#include "sce/c/forge/bytes.h"  /* the view the decode that borrows lends a byte string as, docs/adr/0111 */
#include "sce/c/forge/optional.h"  /* a source of the codec that may be absent, docs/adr/0081 */

#define CODEC_TLV_ENTRY_MIN_BYTES 2
#define CODEC_TLV_ENTRY_MAX_BYTES 34

typedef struct {
    uint8_t entry_type;
    /* variable-length payload (sce:bit-size="length-ref", sce:max-size="32") */
    uint8_t entry_body[32];
    size_t  entry_body_len;
} codec_tlv_entry_t;

/* Decode the next frame from `cursor`. Returns SCE_FORGE_CODEC_OK on
 * success and advances `cursor`; returns SCE_FORGE_CODEC_NEED_MORE_BYTES
 * (without advancing) when the cursor's tail is shorter than the
 * declared minimum frame (RFC §synth-5-B). VLE codecs may also
 * return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW. */
static inline sce_forge_codec_status_t codec_tlv_entry_decode(sce_forge_cursor_t *cursor, codec_tlv_entry_t *out) {
    /* Variable-length codec. RFC §synth-5-B B3 stream-correct shape:
     * a codec without `<sce:field sce:bit-size="tail">` consumes only
     * the bytes it actually decoded (`min_bytes + length_value`)
     * rather than the entire cursor remaining. Codecs WITH a tail
     * field still consume to end (tail's definition forces it). The
     * prior "consume entire cursor" behaviour deferred to "the first
     * multi-frame consumer" — the TLV chain is that consumer, so
     * length-ref entry codecs now decode-iterably from a shared
     * cursor without each entry eating the next entry's bytes. */
    size_t _frame_len = sce_forge_cursor_remaining(cursor);
    if (_frame_len < CODEC_TLV_ENTRY_MIN_BYTES) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    const uint8_t *raw = sce_forge_cursor_peek(cursor, _frame_len);
    if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    size_t _consumed = CODEC_TLV_ENTRY_MIN_BYTES;
    out->entry_type = raw[0];
    const uint8_t _d_entry_len = raw[1];
    {
        if (_d_entry_len > 32) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        size_t _n = (size_t)_d_entry_len;
        if (2 + _n > _frame_len) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        memcpy(out->entry_body, raw + 2, _n);
        out->entry_body_len = _n;
        if (2 + _n > _consumed) _consumed = 2 + _n;
    }
    if (!sce_forge_cursor_advance(cursor, _consumed)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    return SCE_FORGE_CODEC_OK;
}

/* A value of the codec that owns no bytes (docs/adr/0111, amendment of
 * 2026-12-08): the members of codec_tlv_entry_t, but the byte string is a view
 * of the bytes it was decoded from, where they lie, and no array. It is good
 * for as long as those bytes stand. It is read, and neither kept nor
 * encoded: codec_tlv_entry_t is the value that owns its bytes. */
typedef struct {
    uint8_t entry_type;
    /* the bytes of the frame (sce:bit-size="length-ref"), where the cursor read them */
    sce_forge_bytes_view_t entry_body;
} codec_tlv_entry_borrowed_t;

/* Decode the next frame from `cursor` as codec_tlv_entry_decode does, lending the
 * byte string and copying none of it. The same frames are refused, each with
 * the same status, and the cursor is moved by the same bytes; the one
 * refusal it has none of is the capacity a deployment gives the byte
 * string's array (docs/adr/0077 §7), as this value has no array. */
static inline sce_forge_codec_status_t codec_tlv_entry_decode_borrowed(sce_forge_cursor_t *cursor, codec_tlv_entry_borrowed_t *out) {
    size_t _frame_len = sce_forge_cursor_remaining(cursor);
    if (_frame_len < CODEC_TLV_ENTRY_MIN_BYTES) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    const uint8_t *raw = sce_forge_cursor_peek(cursor, _frame_len);
    if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    size_t _consumed = CODEC_TLV_ENTRY_MIN_BYTES;
    out->entry_type = raw[0];
    const uint8_t _d_entry_len = raw[1];
    {
        if (_d_entry_len > 32) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        size_t _n = (size_t)_d_entry_len;
        if (2 + _n > _frame_len) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        out->entry_body.data = raw + 2;
        out->entry_body.len = _n;
        if (2 + _n > _consumed) _consumed = 2 + _n;
    }
    if (!sce_forge_cursor_advance(cursor, _consumed)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    return SCE_FORGE_CODEC_OK;
}

/* The `entry_body` element of codec_tlv_entry_t: a byte string of 0 to 32 bytes, viewed where it
 * is held, which outlives the view. A view is made by codec_tlv_entry_entry_body_bytes_make, which
 * refuses one outside the bound, so every view holds it (docs/adr/0081 §2)
 * and the encode over a source writes it whole, refusing nothing of it. */
typedef struct {
    const uint8_t *data;
    size_t len;
} codec_tlv_entry_entry_body_bytes_t;

/* Make `*out` a view of the `len` bytes at `data`: SCE_FORGE_CODEC_OK, or
 * the refusal of a byte string outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_tlv_entry_entry_body_bytes_make(codec_tlv_entry_entry_body_bytes_t *out, const uint8_t *data, size_t len) {
    if (!sce_forge_length_within_bound(len, 32)) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    out->data = data;
    out->len = len;
    return SCE_FORGE_CODEC_OK;
}

/* The elements a value of codec_tlv_entry_t presents, which its encode reads
 * (docs/adr/0081 §2): one function for each, handed the context the
 * table is passed with. A value of codec_tlv_entry_t is a source by the table
 * codec_tlv_entry_value_source() answers, its context the value; any other type
 * that presents the elements is one by a table of its own. The encode
 * derives every other element of the frame. */
typedef struct {
    uint8_t (*entry_type)(const void *ctx);
    codec_tlv_entry_entry_body_bytes_t (*entry_body)(const void *ctx);
} codec_tlv_entry_source_t;

/* A source of codec_tlv_entry_t: the table of its elements and the context the
 * table is handed, as a codec that holds one presents it to its encode. */
typedef struct {
    const codec_tlv_entry_source_t *table;
    const void *ctx;
} codec_tlv_entry_source_ref_t;

/* A source of codec_tlv_entry_t that may be absent. */
SCE_OPTIONAL_DECLARE_NAMED(codec_tlv_entry_source_ref_optional, codec_tlv_entry_source_ref_t)

/* The `entry_type` of the codec_tlv_entry_t at `ctx`. */
static inline uint8_t codec_tlv_entry_value_entry_type(const void *ctx) {
    return ((const codec_tlv_entry_t *)ctx)->entry_type;
}

/* The `entry_body` of the codec_tlv_entry_t at `ctx`. */
static inline codec_tlv_entry_entry_body_bytes_t codec_tlv_entry_value_entry_body(const void *ctx) {
    const codec_tlv_entry_t *self = (const codec_tlv_entry_t *)ctx;
    codec_tlv_entry_entry_body_bytes_t view;
    view.data = self->entry_body;
    view.len = self->entry_body_len;
    return view;
}

/* The table that presents a value of codec_tlv_entry_t as a source of it, its
 * context a `const codec_tlv_entry_t *`. One table for every value, in read-only
 * memory. */
static inline const codec_tlv_entry_source_t *codec_tlv_entry_value_source(void) {
    static const codec_tlv_entry_source_t table = {
        codec_tlv_entry_value_entry_type,
        codec_tlv_entry_value_entry_body,
    };
    return &table;
}

/* Write the source `src` presents over `ctx` into `w`, each element read
 * once and written where the codec's encode plan lays it out
 * (docs/adr/0081). It refuses no value: it returns SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW where `w` has no room left. */
static inline sce_forge_codec_status_t codec_tlv_entry_encode_source(const codec_tlv_entry_source_t *src, const void *ctx, sce_forge_writer_t *w) {
    const uint8_t _e_entry_type = src->entry_type(ctx);
    const codec_tlv_entry_entry_body_bytes_t _e_entry_body = src->entry_body(ctx);
    const uint8_t _d_entry_len = (uint8_t)(_e_entry_body.len);
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _e_entry_type));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _d_entry_len));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_bytes(w, _e_entry_body.data, _e_entry_body.len));
    return SCE_FORGE_CODEC_OK;
}

/* Whether `self` is a value of codec_tlv_entry_t: SCE_FORGE_CODEC_OK, or the
 * refusal of an array past the bound of its element's view or list or of a
 * text no UTF-8 holds, in it or in a body or an entry it holds
 * (docs/adr/0081 §2). */
static inline sce_forge_codec_status_t codec_tlv_entry_check_value(const codec_tlv_entry_t *self) {
    if (!sce_forge_length_within_bound(self->entry_body_len, 32)) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    return SCE_FORGE_CODEC_OK;
}

/* RFC §synth-5-B encode-side primary: write `*self` into the caller-
 * owned `*w` writer. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when the writer ran out of capacity.
 * Callers either pre-reserve CODEC_TLV_ENTRY_MAX_BYTES bytes and use
 * `codec_tlv_entry_encode_to_buf` (below), or run the writer themselves
 * for coalesced-send paths. It takes the flag inputs the value does not
 * say: a codec printed from its plan reads the others off the value
 * (docs/adr/0065 §6 R4a), and any other takes every input. */
static inline sce_forge_codec_status_t codec_tlv_entry_encode(const codec_tlv_entry_t *self, sce_forge_writer_t *w) {
    /* The value within its bounds before the first byte (docs/adr/0081 §2). */
    SCE_FORGE_TRY_WRITE(codec_tlv_entry_check_value(self));
    return codec_tlv_entry_encode_source(codec_tlv_entry_value_source(), self, w);
}

/* Heap-free convenience facade: wrap the caller-owned `buf` + `cap`
 * in a writer, run the primary encode, and report the resulting byte
 * count via `*out_len`. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when `cap < CODEC_TLV_ENTRY_MAX_BYTES`
 * was insufficient for this codec's wire bytes. Worst-case bound is
 * `CODEC_TLV_ENTRY_MAX_BYTES` — callers sizing `buf` accordingly never
 * see overflow. */
static inline sce_forge_codec_status_t codec_tlv_entry_encode_to_buf(const codec_tlv_entry_t *self, uint8_t *buf, size_t cap, size_t *out_len) {
    sce_forge_writer_t _w = sce_forge_writer_init_buf(buf, cap);
    sce_forge_codec_status_t _st = codec_tlv_entry_encode(self, &_w);
    *out_len = _w.pos;
    return _st;
}

#endif  /* SCE_C_GENERATED_CODEC_TLV_ENTRY_H */
