// SCE-MAP: codec_chain_has_tagged:11 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CODEC_CHAIN_HAS_TAGGED_H
#define SCE_C_GENERATED_CODEC_CHAIN_HAS_TAGGED_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/text.h"

#include "sce/c/forge/codec.h"
#include "sce/c/forge/optional.h"  /* a field gated by `sce:present-if`, docs/adr/0055 */
#include "codec_chain_has_tagged_entry.h"

#define CODEC_CHAIN_HAS_TAGGED_MIN_BYTES 5
#define CODEC_CHAIN_HAS_TAGGED_MAX_BYTES 13

#ifndef CODEC_CHAIN_HAS_TAGGED_ENTRY_LIST_3
#define CODEC_CHAIN_HAS_TAGGED_ENTRY_LIST_3
/* A list of at most 3 entries of codec_chain_has_tagged_entry_t. */
typedef struct {
    size_t len;
    codec_chain_has_tagged_entry_t data[3];
} codec_chain_has_tagged_entry_list_3_t;

/* The list of the `len` elements at `data`, which the build proved fit its bound. */
static inline codec_chain_has_tagged_entry_list_3_t codec_chain_has_tagged_entry_list_3_of(const codec_chain_has_tagged_entry_t *data, size_t len) {
    codec_chain_has_tagged_entry_list_3_t value = { .len = 0u };
    for (size_t i = 0u; i < len && i < 3u; ++i) {
        value.data[i] = data[i];
    }
    value.len = len < 3u ? len : 3u;
    return value;
}
#endif

/* The arms of the `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t (docs/adr/0065 §6 R4). */
typedef enum {
    CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9_WIDE,
    CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9,
    CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_WIDE,
    CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9_WIDE,
    CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7,
    CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9,
    CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_WIDE,
    CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_NEITHER,
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_kind_t;

/* The `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t where `entries.has(0x7)` holds and `entries.has(0x9)` holds and `header.wide` holds: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entry_list_3_t entries;
    uint8_t priority;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_t;

/* The `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t where `entries.has(0x7)` holds and `entries.has(0x9)` holds and `header.wide` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entry_list_3_t entries;
    uint8_t priority;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_t;

/* The `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t where `entries.has(0x7)` holds and `entries.has(0x9)` does not hold and `header.wide` holds: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entry_list_3_t entries;
    uint8_t priority;
    uint16_t checksum;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_wide_t;

/* The `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t where `entries.has(0x7)` does not hold and `entries.has(0x9)` holds and `header.wide` holds: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entry_list_3_t entries;
    uint8_t priority;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_wide_t;

/* The `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t where `entries.has(0x7)` holds and `entries.has(0x9)` does not hold and `header.wide` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entry_list_3_t entries;
    uint8_t priority;
    uint16_t checksum;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_t;

/* The `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t where `entries.has(0x7)` does not hold and `entries.has(0x9)` holds and `header.wide` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entry_list_3_t entries;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_t;

/* The `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t where `entries.has(0x7)` does not hold and `entries.has(0x9)` does not hold and `header.wide` holds: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entry_list_3_t entries;
    uint8_t priority;
    uint16_t checksum;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_wide_t;

/* The `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t where `entries.has(0x7)` does not hold and `entries.has(0x9)` does not hold and `header.wide` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entry_list_3_t entries;
    uint16_t checksum;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_neither_t;

/* The `entries_has_0x7_has_0x9_header_wide` group of codec_chain_has_tagged_t: the arm the value holds, which `kind`
 * names, each the members present while the gates hold its values
 * (docs/adr/0065 §6 R4). */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_kind_t kind;
    union {
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_t has0x7_has0x9_wide;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_t has0x7_has0x9;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_wide_t has0x7_wide;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_wide_t has0x9_wide;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_t has0x7;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_t has0x9;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_wide_t wide;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_neither_t neither;
    } arm;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_t;


typedef struct {
    uint8_t header;
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_t entries_has_0x7_has_0x9_header_wide;
} codec_chain_has_tagged_t;

/* Decode the next frame from `cursor`. Returns SCE_FORGE_CODEC_OK on
 * success and advances `cursor`; returns SCE_FORGE_CODEC_NEED_MORE_BYTES
 * (without advancing) when the cursor's tail is shorter than the
 * declared minimum frame (RFC §synth-5-B). VLE codecs may also
 * return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_decode(sce_forge_cursor_t *cursor, codec_chain_has_tagged_t *out) {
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
    /* The `entries` chain, read whole before the `entries_has_0x7_has_0x9_header_wide` group it decides
     * is opened in the arm its entries select (docs/adr/0065 §6 R6). */
    codec_chain_has_tagged_entry_list_3_t _k_entries;
    memset(&_k_entries, 0, sizeof _k_entries);
    memset(&out->entries_has_0x7_has_0x9_header_wide, 0, sizeof out->entries_has_0x7_has_0x9_header_wide);
    bool _has_entries_7 = false;
    bool _has_entries_9 = false;
    {
        _k_entries.len = 0;
        bool _more = false;
        for (size_t _i = 0; _i < 3; ++_i) {
            sce_forge_codec_status_t _st = codec_chain_has_tagged_entry_decode(cursor, &_k_entries.data[_k_entries.len]);
            if (_st != SCE_FORGE_CODEC_OK) return _st;
            size_t _just = _k_entries.len;
            _k_entries.len++;
            _more = codec_chain_has_tagged_entry_more(&_k_entries.data[_just]);
            if ((uint64_t)(_k_entries.data[_just].entry_type) == 7ULL) _has_entries_7 = true;
            if ((uint64_t)(_k_entries.data[_just].entry_type) == 9ULL) _has_entries_9 = true;
            if (!_more) break;
        }
        if (_more && sce_forge_cursor_remaining(cursor) == 0) { return SCE_FORGE_CODEC_NEED_MORE_BYTES; }
        if (_more) { return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS; }
    }
    /* The `entries_has_0x7_has_0x9_header_wide` group in the arm the kinds of the `entries` chain the
     * decode noted select (docs/adr/0065 §6 R6). */
    do {
    if ((_has_entries_7) && (_has_entries_9) && ((((uint64_t)out->header >> 0) & 1u) != 0)) {
        out->entries_has_0x7_has_0x9_header_wide.kind = CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9_WIDE;
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries = _k_entries;
        break;
    }
    if ((_has_entries_7) && (_has_entries_9) && ((((uint64_t)out->header >> 0) & 1u) == 0)) {
        out->entries_has_0x7_has_0x9_header_wide.kind = CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9;
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries = _k_entries;
        break;
    }
    if ((_has_entries_7) && (!_has_entries_9) && ((((uint64_t)out->header >> 0) & 1u) != 0)) {
        out->entries_has_0x7_has_0x9_header_wide.kind = CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_WIDE;
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries = _k_entries;
        break;
    }
    if ((!_has_entries_7) && (_has_entries_9) && ((((uint64_t)out->header >> 0) & 1u) != 0)) {
        out->entries_has_0x7_has_0x9_header_wide.kind = CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9_WIDE;
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries = _k_entries;
        break;
    }
    if ((_has_entries_7) && (!_has_entries_9) && ((((uint64_t)out->header >> 0) & 1u) == 0)) {
        out->entries_has_0x7_has_0x9_header_wide.kind = CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7;
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries = _k_entries;
        break;
    }
    if ((!_has_entries_7) && (_has_entries_9) && ((((uint64_t)out->header >> 0) & 1u) == 0)) {
        out->entries_has_0x7_has_0x9_header_wide.kind = CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9;
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries = _k_entries;
        break;
    }
    if ((!_has_entries_7) && (!_has_entries_9) && ((((uint64_t)out->header >> 0) & 1u) != 0)) {
        out->entries_has_0x7_has_0x9_header_wide.kind = CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_WIDE;
        out->entries_has_0x7_has_0x9_header_wide.arm.wide.entries = _k_entries;
        break;
    }
        out->entries_has_0x7_has_0x9_header_wide.kind = CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_NEITHER;
        out->entries_has_0x7_has_0x9_header_wide.arm.neither.entries = _k_entries;
    } while (0);
    uint8_t _d_priority = 0;
    if (_has_entries_7 || (out->header & 0x01) != 0) {
        const uint8_t *raw = sce_forge_cursor_peek(cursor, 1);
        if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        _d_priority = (uint8_t)(raw[0]);
        if (!sce_forge_cursor_advance(cursor, 1)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    uint16_t _d_checksum = 0;
    if (!_has_entries_9) {
        const uint8_t *raw = sce_forge_cursor_peek(cursor, 2);
        if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        _d_checksum = (uint16_t)(((uint16_t)raw[0] << 8) | raw[1]);
        if (!sce_forge_cursor_advance(cursor, 2)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    /* The numbers of the `entries_has_0x7_has_0x9_header_wide` group, read into locals, set in the arm
     * the decode opened (docs/adr/0065 §6 R4). */
    if (out->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9_WIDE) {
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.priority = _d_priority;
    }
    if (out->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9) {
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.priority = _d_priority;
    }
    if (out->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_WIDE) {
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.priority = _d_priority;
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.checksum = _d_checksum;
    }
    if (out->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9_WIDE) {
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.priority = _d_priority;
    }
    if (out->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7) {
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7.priority = _d_priority;
        out->entries_has_0x7_has_0x9_header_wide.arm.has0x7.checksum = _d_checksum;
    }
    if (out->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_WIDE) {
        out->entries_has_0x7_has_0x9_header_wide.arm.wide.priority = _d_priority;
        out->entries_has_0x7_has_0x9_header_wide.arm.wide.checksum = _d_checksum;
    }
    if (out->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_NEITHER) {
        out->entries_has_0x7_has_0x9_header_wide.arm.neither.checksum = _d_checksum;
    }
    return SCE_FORGE_CODEC_OK;
}

/* The `entries` element of codec_chain_has_tagged_t: a list of 1 to 3 entries of codec_chain_has_tagged_entry_t,
 * walked where it is held, which outlives the list. A list is made by
 * codec_chain_has_tagged_entries_list_make, which walks it once, counts its entries and refuses one
 * outside the bound, so every list holds it (docs/adr/0081 §2) and the
 * encode over a source writes its `count` entries, refusing nothing of
 * the count. */
typedef struct {
    const sce_forge_walk_t *walk;
    const void *ctx;
    const codec_chain_has_tagged_entry_source_t *entry;
    size_t count;
} codec_chain_has_tagged_entries_list_t;

/* Make `*out` the list `walk` presents over `ctx`, each entry a source of
 * codec_chain_has_tagged_entry_t by `entry`: SCE_FORGE_CODEC_OK, or the refusal of a list
 * outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_entries_list_make(codec_chain_has_tagged_entries_list_t *out, const sce_forge_walk_t *walk, const void *ctx, const codec_chain_has_tagged_entry_source_t *entry) {
    size_t count = 0;
    for (const void *at = walk->begin(ctx); at != NULL; at = walk->next(ctx, at)) {
        ++count;
        if (!sce_forge_length_within_bound(count, 3)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
    }
    if (count < 1u) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    out->walk = walk;
    out->ctx = ctx;
    out->entry = entry;
    out->count = count;
    return SCE_FORGE_CODEC_OK;
}

/* A list of codec_chain_has_tagged_entries_list_t that may be absent: absent where the gate leaves the
 * element out. */
SCE_OPTIONAL_DECLARE_NAMED(codec_chain_has_tagged_entries_list_optional, codec_chain_has_tagged_entries_list_t)

/* The `entries` chain a source of codec_chain_has_tagged_t presents in the `has0x7_has0x9_wide` arm of
 * its `entries_has_0x7_has_0x9_header_wide` group: the chain whole, holding an entry of each kind of 0x7, 0x9 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_tagged_entries_list_t list;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_make(codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_ref_t *out, codec_chain_has_tagged_entries_list_t list) {
    bool has_0x7 = false;
    bool has_0x9 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((uint64_t)list.entry->entry_type(at));
        if (kind == 0x7ull) {
            has_0x7 = true;
        }
        if (kind == 0x9ull) {
            has_0x9 = true;
        }
    }
    if (!has_0x7 || !has_0x9) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `entries` chain a source of codec_chain_has_tagged_t presents in the `has0x7_has0x9` arm of
 * its `entries_has_0x7_has_0x9_header_wide` group: the chain whole, holding an entry of each kind of 0x7, 0x9 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_tagged_entries_list_t list;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_make(codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_ref_t *out, codec_chain_has_tagged_entries_list_t list) {
    bool has_0x7 = false;
    bool has_0x9 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((uint64_t)list.entry->entry_type(at));
        if (kind == 0x7ull) {
            has_0x7 = true;
        }
        if (kind == 0x9ull) {
            has_0x9 = true;
        }
    }
    if (!has_0x7 || !has_0x9) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `entries` chain a source of codec_chain_has_tagged_t presents in the `has0x7_wide` arm of
 * its `entries_has_0x7_has_0x9_header_wide` group: the chain whole, holding an entry of each kind of 0x7 and none of 0x9 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_tagged_entries_list_t list;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_make(codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_ref_t *out, codec_chain_has_tagged_entries_list_t list) {
    bool has_0x7 = false;
    bool has_0x9 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((uint64_t)list.entry->entry_type(at));
        if (kind == 0x7ull) {
            has_0x7 = true;
        }
        if (kind == 0x9ull) {
            has_0x9 = true;
        }
    }
    if (!has_0x7 || has_0x9) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `entries` chain a source of codec_chain_has_tagged_t presents in the `has0x9_wide` arm of
 * its `entries_has_0x7_has_0x9_header_wide` group: the chain whole, holding an entry of each kind of 0x9 and none of 0x7 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_tagged_entries_list_t list;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_make(codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_ref_t *out, codec_chain_has_tagged_entries_list_t list) {
    bool has_0x9 = false;
    bool has_0x7 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((uint64_t)list.entry->entry_type(at));
        if (kind == 0x9ull) {
            has_0x9 = true;
        }
        if (kind == 0x7ull) {
            has_0x7 = true;
        }
    }
    if (!has_0x9 || has_0x7) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `entries` chain a source of codec_chain_has_tagged_t presents in the `has0x7` arm of
 * its `entries_has_0x7_has_0x9_header_wide` group: the chain whole, holding an entry of each kind of 0x7 and none of 0x9 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_entries_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_tagged_entries_list_t list;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_entries_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_entries_make(codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_entries_ref_t *out, codec_chain_has_tagged_entries_list_t list) {
    bool has_0x7 = false;
    bool has_0x9 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((uint64_t)list.entry->entry_type(at));
        if (kind == 0x7ull) {
            has_0x7 = true;
        }
        if (kind == 0x9ull) {
            has_0x9 = true;
        }
    }
    if (!has_0x7 || has_0x9) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `entries` chain a source of codec_chain_has_tagged_t presents in the `has0x9` arm of
 * its `entries_has_0x7_has_0x9_header_wide` group: the chain whole, holding an entry of each kind of 0x9 and none of 0x7 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_entries_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_tagged_entries_list_t list;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_entries_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_entries_make(codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_entries_ref_t *out, codec_chain_has_tagged_entries_list_t list) {
    bool has_0x9 = false;
    bool has_0x7 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((uint64_t)list.entry->entry_type(at));
        if (kind == 0x9ull) {
            has_0x9 = true;
        }
        if (kind == 0x7ull) {
            has_0x7 = true;
        }
    }
    if (!has_0x9 || has_0x7) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `entries` chain a source of codec_chain_has_tagged_t presents in the `wide` arm of
 * its `entries_has_0x7_has_0x9_header_wide` group: the chain whole, holding none of 0x7, 0x9 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_wide_entries_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_tagged_entries_list_t list;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_wide_entries_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_wide_entries_make(codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_wide_entries_ref_t *out, codec_chain_has_tagged_entries_list_t list) {
    bool has_0x7 = false;
    bool has_0x9 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((uint64_t)list.entry->entry_type(at));
        if (kind == 0x7ull) {
            has_0x7 = true;
        }
        if (kind == 0x9ull) {
            has_0x9 = true;
        }
    }
    if (has_0x7 || has_0x9) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `entries` chain a source of codec_chain_has_tagged_t presents in the `neither` arm of
 * its `entries_has_0x7_has_0x9_header_wide` group: the chain whole, holding none of 0x7, 0x9 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_neither_entries_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_tagged_entries_list_t list;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_neither_entries_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_neither_entries_make(codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_neither_entries_ref_t *out, codec_chain_has_tagged_entries_list_t list) {
    bool has_0x7 = false;
    bool has_0x9 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((uint64_t)list.entry->entry_type(at));
        if (kind == 0x7ull) {
            has_0x7 = true;
        }
        if (kind == 0x9ull) {
            has_0x9 = true;
        }
    }
    if (has_0x7 || has_0x9) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `entries_has_0x7_has_0x9_header_wide` group a source of codec_chain_has_tagged_t presents where `entries.has(0x7)` holds and `entries.has(0x9)` holds and `header.wide` holds: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_ref_t entries;
    uint8_t priority;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_ref_t;

/* The `entries_has_0x7_has_0x9_header_wide` group a source of codec_chain_has_tagged_t presents where `entries.has(0x7)` holds and `entries.has(0x9)` holds and `header.wide` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_ref_t entries;
    uint8_t priority;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_ref_t;

/* The `entries_has_0x7_has_0x9_header_wide` group a source of codec_chain_has_tagged_t presents where `entries.has(0x7)` holds and `entries.has(0x9)` does not hold and `header.wide` holds: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_ref_t entries;
    uint8_t priority;
    uint16_t checksum;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_wide_ref_t;

/* The `entries_has_0x7_has_0x9_header_wide` group a source of codec_chain_has_tagged_t presents where `entries.has(0x7)` does not hold and `entries.has(0x9)` holds and `header.wide` holds: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_ref_t entries;
    uint8_t priority;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_wide_ref_t;

/* The `entries_has_0x7_has_0x9_header_wide` group a source of codec_chain_has_tagged_t presents where `entries.has(0x7)` holds and `entries.has(0x9)` does not hold and `header.wide` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_entries_ref_t entries;
    uint8_t priority;
    uint16_t checksum;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_ref_t;

/* The `entries_has_0x7_has_0x9_header_wide` group a source of codec_chain_has_tagged_t presents where `entries.has(0x7)` does not hold and `entries.has(0x9)` holds and `header.wide` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_entries_ref_t entries;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_ref_t;

/* The `entries_has_0x7_has_0x9_header_wide` group a source of codec_chain_has_tagged_t presents where `entries.has(0x7)` does not hold and `entries.has(0x9)` does not hold and `header.wide` holds: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_wide_entries_ref_t entries;
    uint8_t priority;
    uint16_t checksum;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_wide_ref_t;

/* The `entries_has_0x7_has_0x9_header_wide` group a source of codec_chain_has_tagged_t presents where `entries.has(0x7)` does not hold and `entries.has(0x9)` does not hold and `header.wide` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_neither_entries_ref_t entries;
    uint16_t checksum;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_neither_ref_t;

/* The `entries_has_0x7_has_0x9_header_wide` group a source of codec_chain_has_tagged_t presents: the arm the value holds, which `kind`
 * names, each the members present while the gates hold its values
 * (docs/adr/0065 §6 R4). */
typedef struct {
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_kind_t kind;
    union {
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_ref_t has0x7_has0x9_wide;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_ref_t has0x7_has0x9;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_wide_ref_t has0x7_wide;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_wide_ref_t has0x9_wide;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x7_ref_t has0x7;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_has0x9_ref_t has0x9;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_wide_ref_t wide;
        codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_neither_ref_t neither;
    } arm;
} codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_ref_t;

/* The elements a value of codec_chain_has_tagged_t presents, which its encode reads
 * (docs/adr/0081 §2): one function for each, handed the context the
 * table is passed with. A value of codec_chain_has_tagged_t is a source by the table
 * codec_chain_has_tagged_value_source() answers, its context the value; any other type
 * that presents the elements is one by a table of its own. The encode
 * derives every other element of the frame. */
typedef struct {
    uint8_t (*header)(const void *ctx);
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_ref_t (*entries_has_0x7_has_0x9_header_wide)(const void *ctx);
} codec_chain_has_tagged_source_t;

/* A source of codec_chain_has_tagged_t: the table of its elements and the context the
 * table is handed, as a codec that holds one presents it to its encode. */
typedef struct {
    const codec_chain_has_tagged_source_t *table;
    const void *ctx;
} codec_chain_has_tagged_source_ref_t;

/* A source of codec_chain_has_tagged_t that may be absent. */
SCE_OPTIONAL_DECLARE_NAMED(codec_chain_has_tagged_source_ref_optional, codec_chain_has_tagged_source_ref_t)

/* The `header` of the codec_chain_has_tagged_t at `ctx`. */
static inline uint8_t codec_chain_has_tagged_field_header(const void *ctx) {
    return ((const codec_chain_has_tagged_t *)ctx)->header;
}

/* The first entry of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of the
 * codec_chain_has_tagged_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_begin(const void *ctx) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    return self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.len > 0u ? (const void *)&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.data[0] : NULL;
}

/* The entry after `entry` of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of
 * the codec_chain_has_tagged_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_next(const void *ctx, const void *entry) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    const codec_chain_has_tagged_entry_t *at = (const codec_chain_has_tagged_entry_t *)entry + 1;
    return at < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.data + self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.len ? (const void *)at : NULL;
}

/* The first entry of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of the
 * codec_chain_has_tagged_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_begin(const void *ctx) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    return self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.len > 0u ? (const void *)&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.data[0] : NULL;
}

/* The entry after `entry` of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of
 * the codec_chain_has_tagged_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_next(const void *ctx, const void *entry) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    const codec_chain_has_tagged_entry_t *at = (const codec_chain_has_tagged_entry_t *)entry + 1;
    return at < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.data + self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.len ? (const void *)at : NULL;
}

/* The first entry of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of the
 * codec_chain_has_tagged_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_begin(const void *ctx) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    return self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.len > 0u ? (const void *)&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.data[0] : NULL;
}

/* The entry after `entry` of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of
 * the codec_chain_has_tagged_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_next(const void *ctx, const void *entry) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    const codec_chain_has_tagged_entry_t *at = (const codec_chain_has_tagged_entry_t *)entry + 1;
    return at < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.data + self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.len ? (const void *)at : NULL;
}

/* The first entry of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of the
 * codec_chain_has_tagged_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_begin(const void *ctx) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    return self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.len > 0u ? (const void *)&self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.data[0] : NULL;
}

/* The entry after `entry` of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of
 * the codec_chain_has_tagged_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_next(const void *ctx, const void *entry) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    const codec_chain_has_tagged_entry_t *at = (const codec_chain_has_tagged_entry_t *)entry + 1;
    return at < self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.data + self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.len ? (const void *)at : NULL;
}

/* The first entry of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of the
 * codec_chain_has_tagged_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_entries_begin(const void *ctx) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    return self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.len > 0u ? (const void *)&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.data[0] : NULL;
}

/* The entry after `entry` of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of
 * the codec_chain_has_tagged_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_entries_next(const void *ctx, const void *entry) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    const codec_chain_has_tagged_entry_t *at = (const codec_chain_has_tagged_entry_t *)entry + 1;
    return at < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.data + self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.len ? (const void *)at : NULL;
}

/* The first entry of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of the
 * codec_chain_has_tagged_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_entries_begin(const void *ctx) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    return self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.len > 0u ? (const void *)&self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.data[0] : NULL;
}

/* The entry after `entry` of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of
 * the codec_chain_has_tagged_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_entries_next(const void *ctx, const void *entry) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    const codec_chain_has_tagged_entry_t *at = (const codec_chain_has_tagged_entry_t *)entry + 1;
    return at < self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.data + self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.len ? (const void *)at : NULL;
}

/* The first entry of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of the
 * codec_chain_has_tagged_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_wide_entries_begin(const void *ctx) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    return self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.len > 0u ? (const void *)&self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.data[0] : NULL;
}

/* The entry after `entry` of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of
 * the codec_chain_has_tagged_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_wide_entries_next(const void *ctx, const void *entry) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    const codec_chain_has_tagged_entry_t *at = (const codec_chain_has_tagged_entry_t *)entry + 1;
    return at < self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.data + self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.len ? (const void *)at : NULL;
}

/* The first entry of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of the
 * codec_chain_has_tagged_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_neither_entries_begin(const void *ctx) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    return self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.len > 0u ? (const void *)&self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.data[0] : NULL;
}

/* The entry after `entry` of the `entries` of the `entries_has_0x7_has_0x9_header_wide` group of
 * the codec_chain_has_tagged_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_neither_entries_next(const void *ctx, const void *entry) {
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    const codec_chain_has_tagged_entry_t *at = (const codec_chain_has_tagged_entry_t *)entry + 1;
    return at < self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.data + self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.len ? (const void *)at : NULL;
}

/* The `entries_has_0x7_has_0x9_header_wide` group of the codec_chain_has_tagged_t at `ctx`, each member presented
 * where the value holds it. */
static inline codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_ref_t codec_chain_has_tagged_field_entries_has_0x7_has_0x9_header_wide(const void *ctx) {
    static const sce_forge_walk_t codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_walk = {
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_begin,
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_next,
    };
    static const sce_forge_walk_t codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_walk = {
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_begin,
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_next,
    };
    static const sce_forge_walk_t codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_walk = {
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_begin,
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_next,
    };
    static const sce_forge_walk_t codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_walk = {
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_begin,
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_next,
    };
    static const sce_forge_walk_t codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_entries_walk = {
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_entries_begin,
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_entries_next,
    };
    static const sce_forge_walk_t codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_entries_walk = {
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_entries_begin,
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_entries_next,
    };
    static const sce_forge_walk_t codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_wide_entries_walk = {
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_wide_entries_begin,
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_wide_entries_next,
    };
    static const sce_forge_walk_t codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_neither_entries_walk = {
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_neither_entries_begin,
        codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_neither_entries_next,
    };
    const codec_chain_has_tagged_t *self = (const codec_chain_has_tagged_t *)ctx;
    codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_ref_t ref;
    memset(&ref, 0, sizeof ref);
    ref.kind = self->entries_has_0x7_has_0x9_header_wide.kind;
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9_WIDE) {
        ref.arm.has0x7_has0x9_wide.entries.list.walk = &codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_wide_entries_walk;
        ref.arm.has0x7_has0x9_wide.entries.list.ctx = ctx;
        ref.arm.has0x7_has0x9_wide.entries.list.entry = codec_chain_has_tagged_entry_value_source();
        ref.arm.has0x7_has0x9_wide.entries.list.count = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.len;
        ref.arm.has0x7_has0x9_wide.priority = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.priority;
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9) {
        ref.arm.has0x7_has0x9.entries.list.walk = &codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_has0x9_entries_walk;
        ref.arm.has0x7_has0x9.entries.list.ctx = ctx;
        ref.arm.has0x7_has0x9.entries.list.entry = codec_chain_has_tagged_entry_value_source();
        ref.arm.has0x7_has0x9.entries.list.count = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.len;
        ref.arm.has0x7_has0x9.priority = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.priority;
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_WIDE) {
        ref.arm.has0x7_wide.entries.list.walk = &codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_wide_entries_walk;
        ref.arm.has0x7_wide.entries.list.ctx = ctx;
        ref.arm.has0x7_wide.entries.list.entry = codec_chain_has_tagged_entry_value_source();
        ref.arm.has0x7_wide.entries.list.count = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.len;
        ref.arm.has0x7_wide.priority = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.priority;
        ref.arm.has0x7_wide.checksum = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.checksum;
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9_WIDE) {
        ref.arm.has0x9_wide.entries.list.walk = &codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_wide_entries_walk;
        ref.arm.has0x9_wide.entries.list.ctx = ctx;
        ref.arm.has0x9_wide.entries.list.entry = codec_chain_has_tagged_entry_value_source();
        ref.arm.has0x9_wide.entries.list.count = self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.len;
        ref.arm.has0x9_wide.priority = self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.priority;
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7) {
        ref.arm.has0x7.entries.list.walk = &codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x7_entries_walk;
        ref.arm.has0x7.entries.list.ctx = ctx;
        ref.arm.has0x7.entries.list.entry = codec_chain_has_tagged_entry_value_source();
        ref.arm.has0x7.entries.list.count = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.len;
        ref.arm.has0x7.priority = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.priority;
        ref.arm.has0x7.checksum = self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.checksum;
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9) {
        ref.arm.has0x9.entries.list.walk = &codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_has0x9_entries_walk;
        ref.arm.has0x9.entries.list.ctx = ctx;
        ref.arm.has0x9.entries.list.entry = codec_chain_has_tagged_entry_value_source();
        ref.arm.has0x9.entries.list.count = self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.len;
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_WIDE) {
        ref.arm.wide.entries.list.walk = &codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_wide_entries_walk;
        ref.arm.wide.entries.list.ctx = ctx;
        ref.arm.wide.entries.list.entry = codec_chain_has_tagged_entry_value_source();
        ref.arm.wide.entries.list.count = self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.len;
        ref.arm.wide.priority = self->entries_has_0x7_has_0x9_header_wide.arm.wide.priority;
        ref.arm.wide.checksum = self->entries_has_0x7_has_0x9_header_wide.arm.wide.checksum;
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_NEITHER) {
        ref.arm.neither.entries.list.walk = &codec_chain_has_tagged_walk_entries_has_0x7_has_0x9_header_wide_neither_entries_walk;
        ref.arm.neither.entries.list.ctx = ctx;
        ref.arm.neither.entries.list.entry = codec_chain_has_tagged_entry_value_source();
        ref.arm.neither.entries.list.count = self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.len;
        ref.arm.neither.checksum = self->entries_has_0x7_has_0x9_header_wide.arm.neither.checksum;
    }
    return ref;
}

/* The table that presents a value of codec_chain_has_tagged_t as a source of it, its
 * context a `const codec_chain_has_tagged_t *`. One table for every value, in read-only
 * memory. */
static inline const codec_chain_has_tagged_source_t *codec_chain_has_tagged_value_source(void) {
    static const codec_chain_has_tagged_source_t table = {
        codec_chain_has_tagged_field_header,
        codec_chain_has_tagged_field_entries_has_0x7_has_0x9_header_wide,
    };
    return &table;
}

/* Write the source `src` presents over `ctx` into `w`, each element read
 * once and written where the codec's encode plan lays it out
 * (docs/adr/0081). It refuses no value: it returns SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW where `w` has no room left. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_encode_source(const codec_chain_has_tagged_source_t *src, const void *ctx, sce_forge_writer_t *w) {
    const uint8_t _e_header = src->header(ctx);
    const codec_chain_has_tagged_entries_has_0x7_has_0x9_header_wide_ref_t _e_entries_has_0x7_has_0x9_header_wide = src->entries_has_0x7_has_0x9_header_wide(ctx);
    const codec_chain_has_tagged_entries_list_optional_t _e_entries = (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9_WIDE ? codec_chain_has_tagged_entries_list_optional_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.list) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9 ? codec_chain_has_tagged_entries_list_optional_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.list) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_WIDE ? codec_chain_has_tagged_entries_list_optional_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.list) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9_WIDE ? codec_chain_has_tagged_entries_list_optional_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.list) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7 ? codec_chain_has_tagged_entries_list_optional_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.list) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9 ? codec_chain_has_tagged_entries_list_optional_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.list) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_WIDE ? codec_chain_has_tagged_entries_list_optional_some(_e_entries_has_0x7_has_0x9_header_wide.arm.wide.entries.list) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_NEITHER ? codec_chain_has_tagged_entries_list_optional_some(_e_entries_has_0x7_has_0x9_header_wide.arm.neither.entries.list) : codec_chain_has_tagged_entries_list_optional_none()))))))));
    const sce_optional_uint8_t _e_priority = (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9_WIDE ? sce_optional_uint8_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.priority) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9 ? sce_optional_uint8_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.priority) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_WIDE ? sce_optional_uint8_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.priority) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9_WIDE ? sce_optional_uint8_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.priority) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7 ? sce_optional_uint8_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7.priority) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_WIDE ? sce_optional_uint8_some(_e_entries_has_0x7_has_0x9_header_wide.arm.wide.priority) : sce_optional_uint8_none()))))));
    const sce_optional_uint16_t _e_checksum = (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_WIDE ? sce_optional_uint16_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.checksum) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7 ? sce_optional_uint16_some(_e_entries_has_0x7_has_0x9_header_wide.arm.has0x7.checksum) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_WIDE ? sce_optional_uint16_some(_e_entries_has_0x7_has_0x9_header_wide.arm.wide.checksum) : (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_NEITHER ? sce_optional_uint16_some(_e_entries_has_0x7_has_0x9_header_wide.arm.neither.checksum) : sce_optional_uint16_none()))));
    uint64_t _f_header = (uint64_t)_e_header;
    _f_header = (_f_header & ~0x1ull) | (uint64_t)((_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9_WIDE) || (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_WIDE) || (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9_WIDE) || (_e_entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_WIDE));
    const uint8_t _c_header = (uint8_t)_f_header;
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _c_header));
    if (_e_entries.present) {
        {
            const void *_at = _e_entries.value.walk->begin(_e_entries.value.ctx);
            for (size_t _i = 0; _i < _e_entries.value.count && _at != NULL; ++_i) {
                codec_chain_has_tagged_entry_overrides_t _o = codec_chain_has_tagged_entry_overrides_none();
                _o.ctl_more = sce_optional_bool_some(_i + 1u < _e_entries.value.count);
                SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_entry_encode_source_overriding(_e_entries.value.entry, _at, w, _o));
                _at = _e_entries.value.walk->next(_e_entries.value.ctx, _at);
            }
        }
    }
    if (_e_priority.present) {
        SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _e_priority.value));
    }
    if (_e_checksum.present) {
        SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, (uint8_t)((_e_checksum.value >> 8) & 0xFF)));
        SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, (uint8_t)(_e_checksum.value & 0xFF)));
    }
    return SCE_FORGE_CODEC_OK;
}

/* Whether `self` is a value of codec_chain_has_tagged_t: SCE_FORGE_CODEC_OK, or the
 * refusal of an array past the bound of its element's view or list or of a
 * text no UTF-8 holds, in it or in a body or an entry it holds
 * (docs/adr/0081 §2). */
static inline sce_forge_codec_status_t codec_chain_has_tagged_check_value(const codec_chain_has_tagged_t *self) {
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9_WIDE) {
        if (!sce_forge_length_within_bound(self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.len, 3)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        if (self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.len < 1u) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_entry_check_value(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.data[_i]));
        }
        bool _has_0x7 = false;
        bool _has_0x9 = false;
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.len; ++_i) {
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.data[_i])) == 0x7ull) {
                _has_0x7 = true;
            }
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9_wide.entries.data[_i])) == 0x9ull) {
                _has_0x9 = true;
            }
        }
        if (!_has_0x7 || !_has_0x9) {
            return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
        }
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_HAS0X9) {
        if (!sce_forge_length_within_bound(self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.len, 3)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        if (self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.len < 1u) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_entry_check_value(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.data[_i]));
        }
        bool _has_0x7 = false;
        bool _has_0x9 = false;
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.len; ++_i) {
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.data[_i])) == 0x7ull) {
                _has_0x7 = true;
            }
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_has0x9.entries.data[_i])) == 0x9ull) {
                _has_0x9 = true;
            }
        }
        if (!_has_0x7 || !_has_0x9) {
            return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
        }
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7_WIDE) {
        if (!sce_forge_length_within_bound(self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.len, 3)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        if (self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.len < 1u) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_entry_check_value(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.data[_i]));
        }
        bool _has_0x7 = false;
        bool _has_0x9 = false;
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.len; ++_i) {
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.data[_i])) == 0x7ull) {
                _has_0x7 = true;
            }
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7_wide.entries.data[_i])) == 0x9ull) {
                _has_0x9 = true;
            }
        }
        if (!_has_0x7 || _has_0x9) {
            return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
        }
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9_WIDE) {
        if (!sce_forge_length_within_bound(self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.len, 3)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        if (self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.len < 1u) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_entry_check_value(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.data[_i]));
        }
        bool _has_0x9 = false;
        bool _has_0x7 = false;
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.len; ++_i) {
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.data[_i])) == 0x9ull) {
                _has_0x9 = true;
            }
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x9_wide.entries.data[_i])) == 0x7ull) {
                _has_0x7 = true;
            }
        }
        if (!_has_0x9 || _has_0x7) {
            return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
        }
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7) {
        if (!sce_forge_length_within_bound(self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.len, 3)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        if (self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.len < 1u) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_entry_check_value(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.data[_i]));
        }
        bool _has_0x7 = false;
        bool _has_0x9 = false;
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.len; ++_i) {
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.data[_i])) == 0x7ull) {
                _has_0x7 = true;
            }
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.data[_i])) == 0x9ull) {
                _has_0x9 = true;
            }
        }
        if (!_has_0x7 || _has_0x9) {
            return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
        }
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X9) {
        if (!sce_forge_length_within_bound(self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.len, 3)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        if (self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.len < 1u) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_entry_check_value(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.data[_i]));
        }
        bool _has_0x9 = false;
        bool _has_0x7 = false;
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.len; ++_i) {
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.data[_i])) == 0x9ull) {
                _has_0x9 = true;
            }
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.has0x9.entries.data[_i])) == 0x7ull) {
                _has_0x7 = true;
            }
        }
        if (!_has_0x9 || _has_0x7) {
            return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
        }
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_WIDE) {
        if (!sce_forge_length_within_bound(self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.len, 3)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        if (self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.len < 1u) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_entry_check_value(&self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.data[_i]));
        }
        bool _has_0x7 = false;
        bool _has_0x9 = false;
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.len; ++_i) {
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.data[_i])) == 0x7ull) {
                _has_0x7 = true;
            }
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.wide.entries.data[_i])) == 0x9ull) {
                _has_0x9 = true;
            }
        }
        if (_has_0x7 || _has_0x9) {
            return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
        }
    }
    if (self->entries_has_0x7_has_0x9_header_wide.kind == CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_NEITHER) {
        if (!sce_forge_length_within_bound(self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.len, 3)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        if (self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.len < 1u) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_entry_check_value(&self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.data[_i]));
        }
        bool _has_0x7 = false;
        bool _has_0x9 = false;
        for (size_t _i = 0; _i < self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.len; ++_i) {
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.data[_i])) == 0x7ull) {
                _has_0x7 = true;
            }
            if (((uint64_t)codec_chain_has_tagged_entry_value_source()->entry_type(&self->entries_has_0x7_has_0x9_header_wide.arm.neither.entries.data[_i])) == 0x9ull) {
                _has_0x9 = true;
            }
        }
        if (_has_0x7 || _has_0x9) {
            return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
        }
    }
    return SCE_FORGE_CODEC_OK;
}

/* RFC §synth-5-B encode-side primary: write `*self` into the caller-
 * owned `*w` writer. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when the writer ran out of capacity.
 * Callers either pre-reserve CODEC_CHAIN_HAS_TAGGED_MAX_BYTES bytes and use
 * `codec_chain_has_tagged_encode_to_buf` (below), or run the writer themselves
 * for coalesced-send paths. It takes the flag inputs the value does not
 * say: a codec printed from its plan reads the others off the value
 * (docs/adr/0065 §6 R4a), and any other takes every input. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_encode(const codec_chain_has_tagged_t *self, sce_forge_writer_t *w) {
    /* The value within its bounds before the first byte (docs/adr/0081 §2). */
    SCE_FORGE_TRY_WRITE(codec_chain_has_tagged_check_value(self));
    return codec_chain_has_tagged_encode_source(codec_chain_has_tagged_value_source(), self, w);
}

/* Heap-free convenience facade: wrap the caller-owned `buf` + `cap`
 * in a writer, run the primary encode, and report the resulting byte
 * count via `*out_len`. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when `cap < CODEC_CHAIN_HAS_TAGGED_MAX_BYTES`
 * was insufficient for this codec's wire bytes. Worst-case bound is
 * `CODEC_CHAIN_HAS_TAGGED_MAX_BYTES` — callers sizing `buf` accordingly never
 * see overflow. */
static inline sce_forge_codec_status_t codec_chain_has_tagged_encode_to_buf(const codec_chain_has_tagged_t *self, uint8_t *buf, size_t cap, size_t *out_len) {
    sce_forge_writer_t _w = sce_forge_writer_init_buf(buf, cap);
    sce_forge_codec_status_t _st = codec_chain_has_tagged_encode(self, &_w);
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
static inline bool codec_chain_has_tagged_wide(const codec_chain_has_tagged_t *self) {
    return (self->header & 0x01) != 0;
}

static inline void codec_chain_has_tagged_set_wide(codec_chain_has_tagged_t *self, bool v) {
    if (v) {
        self->header = (uint8_t)(self->header | 0x01);
    } else {
        self->header = (uint8_t)(self->header & (uint8_t)(~(uint8_t)0x01));
    }
}

#endif  /* SCE_C_GENERATED_CODEC_CHAIN_HAS_TAGGED_H */
