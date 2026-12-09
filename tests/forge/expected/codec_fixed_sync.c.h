// SCE-MAP: codec_fixed_sync:15 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CODEC_FIXED_SYNC_H
#define SCE_C_GENERATED_CODEC_FIXED_SYNC_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#include "sce/c/forge/codec.h"
#include "sce/c/forge/optional.h"  /* a source of the codec that may be absent, docs/adr/0081 */
#include "enum_session_state.h"

#define CODEC_FIXED_SYNC_MIN_BYTES 3
#define CODEC_FIXED_SYNC_MAX_BYTES 3

typedef struct {
    /* Every field of the codec is one its document fixes, so the value
     * holds none (docs/adr/0100 §3). C11 §6.7.2.1 requires a struct to
     * declare at least one member; this placeholder is never on the wire. */
    char _reserved;
} codec_fixed_sync_t;

/* Decode the next frame from `cursor`. Returns SCE_FORGE_CODEC_OK on
 * success and advances `cursor`; returns SCE_FORGE_CODEC_NEED_MORE_BYTES
 * (without advancing) when the cursor's tail is shorter than the
 * declared minimum frame (RFC §synth-5-B). VLE codecs may also
 * return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW. */
static inline sce_forge_codec_status_t codec_fixed_sync_decode(sce_forge_cursor_t *cursor, codec_fixed_sync_t *out) {
    /* The value holds its placeholder alone (docs/adr/0100 §3): the read
     * below holds the frame to what the document fixes and sets no member. */
    out->_reserved = 0;
    const uint8_t *raw = sce_forge_cursor_peek(cursor, CODEC_FIXED_SYNC_MIN_BYTES);
    if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    const uint16_t _d_sync = ((uint16_t)raw[0] << 8) | raw[1];
    if (_d_sync != 0xA55A) return SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH;
    const uint8_t _d_mode = raw[2];
    if (_d_mode != 0x2) return SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH;
    if (!sce_forge_cursor_advance(cursor, CODEC_FIXED_SYNC_MIN_BYTES)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    return SCE_FORGE_CODEC_OK;
}

/* The elements a value of codec_fixed_sync_t presents, which its encode reads
 * (docs/adr/0081 §2): one function for each, handed the context the
 * table is passed with. A value of codec_fixed_sync_t is a source by the table
 * codec_fixed_sync_value_source() answers, its context the value; any other type
 * that presents the elements is one by a table of its own. The encode
 * derives every other element of the frame. */
typedef struct {
    /* A C struct declares at least one member; the codec presents no
     * element, so the table has no function. */
    char _reserved;
} codec_fixed_sync_source_t;

/* A source of codec_fixed_sync_t: the table of its elements and the context the
 * table is handed, as a codec that holds one presents it to its encode. */
typedef struct {
    const codec_fixed_sync_source_t *table;
    const void *ctx;
} codec_fixed_sync_source_ref_t;

/* A source of codec_fixed_sync_t that may be absent. */
SCE_OPTIONAL_DECLARE_NAMED(codec_fixed_sync_source_ref_optional, codec_fixed_sync_source_ref_t)

/* The table that presents a value of codec_fixed_sync_t as a source of it, its
 * context a `const codec_fixed_sync_t *`. One table for every value, in read-only
 * memory. */
static inline const codec_fixed_sync_source_t *codec_fixed_sync_value_source(void) {
    static const codec_fixed_sync_source_t table = {
        0,
    };
    return &table;
}

/* Write the source `src` presents over `ctx` into `w`, each element read
 * once and written where the codec's encode plan lays it out
 * (docs/adr/0081). It refuses no value: it returns SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW where `w` has no room left. */
static inline sce_forge_codec_status_t codec_fixed_sync_encode_source(const codec_fixed_sync_source_t *src, const void *ctx, sce_forge_writer_t *w) {
    (void)src;
    (void)ctx;
    const uint16_t _d_sync = 0xA55A;
    const uint8_t _d_mode = 0x2;
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, (uint8_t)((_d_sync >> 8) & 0xFF)));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, (uint8_t)(_d_sync & 0xFF)));
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _d_mode));
    return SCE_FORGE_CODEC_OK;
}

/* Whether `self` is a value of codec_fixed_sync_t: SCE_FORGE_CODEC_OK, or the
 * refusal of an array past the bound of its element's view or list or of a
 * text no UTF-8 holds, in it or in a body or an entry it holds
 * (docs/adr/0081 §2). */
static inline sce_forge_codec_status_t codec_fixed_sync_check_value(const codec_fixed_sync_t *self) {
    (void)self;
    return SCE_FORGE_CODEC_OK;
}

/* RFC §synth-5-B encode-side primary: write `*self` into the caller-
 * owned `*w` writer. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when the writer ran out of capacity.
 * Callers either pre-reserve CODEC_FIXED_SYNC_MAX_BYTES bytes and use
 * `codec_fixed_sync_encode_to_buf` (below), or run the writer themselves
 * for coalesced-send paths. It takes the flag inputs the value does not
 * say: a codec printed from its plan reads the others off the value
 * (docs/adr/0065 §6 R4a), and any other takes every input. */
static inline sce_forge_codec_status_t codec_fixed_sync_encode(const codec_fixed_sync_t *self, sce_forge_writer_t *w) {
    /* The value within its bounds before the first byte (docs/adr/0081 §2). */
    SCE_FORGE_TRY_WRITE(codec_fixed_sync_check_value(self));
    return codec_fixed_sync_encode_source(codec_fixed_sync_value_source(), self, w);
}

/* Heap-free convenience facade: wrap the caller-owned `buf` + `cap`
 * in a writer, run the primary encode, and report the resulting byte
 * count via `*out_len`. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when `cap < CODEC_FIXED_SYNC_MAX_BYTES`
 * was insufficient for this codec's wire bytes. Worst-case bound is
 * `CODEC_FIXED_SYNC_MAX_BYTES` — callers sizing `buf` accordingly never
 * see overflow. */
static inline sce_forge_codec_status_t codec_fixed_sync_encode_to_buf(const codec_fixed_sync_t *self, uint8_t *buf, size_t cap, size_t *out_len) {
    sce_forge_writer_t _w = sce_forge_writer_init_buf(buf, cap);
    sce_forge_codec_status_t _st = codec_fixed_sync_encode(self, &_w);
    *out_len = _w.pos;
    return _st;
}

#endif  /* SCE_C_GENERATED_CODEC_FIXED_SYNC_H */
