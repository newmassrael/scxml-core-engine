// SCE-MAP: codec_scout_zid_body:35 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CODEC_SCOUT_ZID_BODY_H
#define SCE_C_GENERATED_CODEC_SCOUT_ZID_BODY_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/text.h"

#include "sce/c/forge/codec.h"
#include "sce/c/forge/bytes.h"  /* the view the decode that borrows lends a byte string as, docs/adr/0111 */
#include "sce/c/forge/optional.h"  /* a source of the codec that may be absent, docs/adr/0081 */

#define CODEC_SCOUT_ZID_BODY_MIN_BYTES 1
#define CODEC_SCOUT_ZID_BODY_MAX_BYTES 17

typedef struct {
    /* variable-length payload (sce:bit-size="length-ref", sce:max-size="16") */
    uint8_t zid[16];
    size_t  zid_len;
} codec_scout_zid_body_t;

/* Decode the next frame from `cursor`. Returns SCE_FORGE_CODEC_OK on
 * success and advances `cursor`; returns SCE_FORGE_CODEC_NEED_MORE_BYTES
 * (without advancing) when the cursor's tail is shorter than the
 * declared minimum frame (RFC §synth-5-B). VLE codecs may also
 * return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW. */
static inline sce_forge_codec_status_t codec_scout_zid_body_decode(sce_forge_cursor_t *cursor, codec_scout_zid_body_t *out) {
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
    if (_frame_len < CODEC_SCOUT_ZID_BODY_MIN_BYTES) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    const uint8_t *raw = sce_forge_cursor_peek(cursor, _frame_len);
    if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    size_t _consumed = CODEC_SCOUT_ZID_BODY_MIN_BYTES;
    const uint8_t _d_zid_len_m1 = raw[0];
    {
        if (_d_zid_len_m1 > 15) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        size_t _n = (size_t)((int64_t)_d_zid_len_m1 + 1);
        if (1 + _n > _frame_len) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        memcpy(out->zid, raw + 1, _n);
        out->zid_len = _n;
        if (1 + _n > _consumed) _consumed = 1 + _n;
    }
    if (!sce_forge_cursor_advance(cursor, _consumed)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    return SCE_FORGE_CODEC_OK;
}

/* A value of the codec that owns no bytes (docs/adr/0111, amendment of
 * 2026-12-08): the members of codec_scout_zid_body_t, but the byte string is a view
 * of the bytes it was decoded from, where they lie, and no array. It is good
 * for as long as those bytes stand. It is read, and neither kept nor
 * encoded: codec_scout_zid_body_t is the value that owns its bytes. */
typedef struct {
    /* the bytes of the frame (sce:bit-size="length-ref"), where the cursor read them */
    sce_forge_bytes_view_t zid;
} codec_scout_zid_body_borrowed_t;

/* Decode the next frame from `cursor` as codec_scout_zid_body_decode does, lending the
 * byte string and copying none of it. The same frames are refused, each with
 * the same status, and the cursor is moved by the same bytes; the one
 * refusal it has none of is the capacity a deployment gives the byte
 * string's array (docs/adr/0077 §7), as this value has no array. */
static inline sce_forge_codec_status_t codec_scout_zid_body_decode_borrowed(sce_forge_cursor_t *cursor, codec_scout_zid_body_borrowed_t *out) {
    size_t _frame_len = sce_forge_cursor_remaining(cursor);
    if (_frame_len < CODEC_SCOUT_ZID_BODY_MIN_BYTES) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    const uint8_t *raw = sce_forge_cursor_peek(cursor, _frame_len);
    if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    size_t _consumed = CODEC_SCOUT_ZID_BODY_MIN_BYTES;
    const uint8_t _d_zid_len_m1 = raw[0];
    {
        if (_d_zid_len_m1 > 15) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        size_t _n = (size_t)((int64_t)_d_zid_len_m1 + 1);
        if (1 + _n > _frame_len) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        out->zid.data = raw + 1;
        out->zid.len = _n;
        if (1 + _n > _consumed) _consumed = 1 + _n;
    }
    if (!sce_forge_cursor_advance(cursor, _consumed)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    return SCE_FORGE_CODEC_OK;
}

/* The `zid` element of codec_scout_zid_body_t: a byte string of 1 to 16 bytes, viewed where it
 * is held, which outlives the view. A view is made by codec_scout_zid_body_zid_bytes_make, which
 * refuses one outside the bound, so every view holds it (docs/adr/0081 §2)
 * and the encode over a source writes it whole, refusing nothing of it. */
typedef struct {
    const uint8_t *data;
    size_t len;
} codec_scout_zid_body_zid_bytes_t;

/* Make `*out` a view of the `len` bytes at `data`: SCE_FORGE_CODEC_OK, or
 * the refusal of a byte string outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_scout_zid_body_zid_bytes_make(codec_scout_zid_body_zid_bytes_t *out, const uint8_t *data, size_t len) {
    if (len < 1u || !sce_forge_length_within_bound(len, 16)) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    out->data = data;
    out->len = len;
    return SCE_FORGE_CODEC_OK;
}

/* The elements a value of codec_scout_zid_body_t presents, which its encode reads
 * (docs/adr/0081 §2): one function for each, handed the context the
 * table is passed with. A value of codec_scout_zid_body_t is a source by the table
 * codec_scout_zid_body_value_source() answers, its context the value; any other type
 * that presents the elements is one by a table of its own. The encode
 * derives every other element of the frame. */
typedef struct {
    codec_scout_zid_body_zid_bytes_t (*zid)(const void *ctx);
} codec_scout_zid_body_source_t;

/* A source of codec_scout_zid_body_t: the table of its elements and the context the
 * table is handed, as a codec that holds one presents it to its encode. */
typedef struct {
    const codec_scout_zid_body_source_t *table;
    const void *ctx;
} codec_scout_zid_body_source_ref_t;

/* A source of codec_scout_zid_body_t that may be absent. */
SCE_OPTIONAL_DECLARE_NAMED(codec_scout_zid_body_source_ref_optional, codec_scout_zid_body_source_ref_t)

/* The `zid` of the codec_scout_zid_body_t at `ctx`. */
static inline codec_scout_zid_body_zid_bytes_t codec_scout_zid_body_value_zid(const void *ctx) {
    const codec_scout_zid_body_t *self = (const codec_scout_zid_body_t *)ctx;
    codec_scout_zid_body_zid_bytes_t view;
    view.data = self->zid;
    view.len = self->zid_len;
    return view;
}

/* The table that presents a value of codec_scout_zid_body_t as a source of it, its
 * context a `const codec_scout_zid_body_t *`. One table for every value, in read-only
 * memory. */
static inline const codec_scout_zid_body_source_t *codec_scout_zid_body_value_source(void) {
    static const codec_scout_zid_body_source_t table = {
        codec_scout_zid_body_value_zid,
    };
    return &table;
}

/* Write the source `src` presents over `ctx` into `w`, each element read
 * once and written where the codec's encode plan lays it out
 * (docs/adr/0081). It refuses no value: it returns SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW where `w` has no room left. */
static inline sce_forge_codec_status_t codec_scout_zid_body_encode_source(const codec_scout_zid_body_source_t *src, const void *ctx, sce_forge_writer_t *w) {
    const codec_scout_zid_body_zid_bytes_t _e_zid = src->zid(ctx);
    const uint8_t _d_zid_len_m1 = (uint8_t)(_e_zid.len - 1u);
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _d_zid_len_m1));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_bytes(w, _e_zid.data, _e_zid.len));
    return SCE_FORGE_CODEC_OK;
}

/* Whether `self` is a value of codec_scout_zid_body_t: SCE_FORGE_CODEC_OK, or the
 * refusal of an array past the bound of its element's view or list or of a
 * text no UTF-8 holds, in it or in a body or an entry it holds
 * (docs/adr/0081 §2). */
static inline sce_forge_codec_status_t codec_scout_zid_body_check_value(const codec_scout_zid_body_t *self) {
    if (self->zid_len < 1u || !sce_forge_length_within_bound(self->zid_len, 16)) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    return SCE_FORGE_CODEC_OK;
}

/* RFC §synth-5-B encode-side primary: write `*self` into the caller-
 * owned `*w` writer. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when the writer ran out of capacity.
 * Callers either pre-reserve CODEC_SCOUT_ZID_BODY_MAX_BYTES bytes and use
 * `codec_scout_zid_body_encode_to_buf` (below), or run the writer themselves
 * for coalesced-send paths. It takes the flag inputs the value does not
 * say: a codec printed from its plan reads the others off the value
 * (docs/adr/0065 §6 R4a), and any other takes every input. */
static inline sce_forge_codec_status_t codec_scout_zid_body_encode(const codec_scout_zid_body_t *self, sce_forge_writer_t *w) {
    /* The value within its bounds before the first byte (docs/adr/0081 §2). */
    SCE_FORGE_TRY_WRITE(codec_scout_zid_body_check_value(self));
    return codec_scout_zid_body_encode_source(codec_scout_zid_body_value_source(), self, w);
}

/* Heap-free convenience facade: wrap the caller-owned `buf` + `cap`
 * in a writer, run the primary encode, and report the resulting byte
 * count via `*out_len`. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when `cap < CODEC_SCOUT_ZID_BODY_MAX_BYTES`
 * was insufficient for this codec's wire bytes. Worst-case bound is
 * `CODEC_SCOUT_ZID_BODY_MAX_BYTES` — callers sizing `buf` accordingly never
 * see overflow. */
static inline sce_forge_codec_status_t codec_scout_zid_body_encode_to_buf(const codec_scout_zid_body_t *self, uint8_t *buf, size_t cap, size_t *out_len) {
    sce_forge_writer_t _w = sce_forge_writer_init_buf(buf, cap);
    sce_forge_codec_status_t _st = codec_scout_zid_body_encode(self, &_w);
    *out_len = _w.pos;
    return _st;
}

#endif  /* SCE_C_GENERATED_CODEC_SCOUT_ZID_BODY_H */
