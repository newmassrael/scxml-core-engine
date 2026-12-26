// SCE-MAP: codec_chain_has_envelope:23 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CODEC_CHAIN_HAS_ENVELOPE_H
#define SCE_C_GENERATED_CODEC_CHAIN_HAS_ENVELOPE_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/text.h"

#include "sce/c/forge/codec.h"
#include "sce/c/forge/optional.h"  /* a field gated by `sce:present-if`, docs/adr/0055 */
#include "codec_zenoh_ext_entry.h"
#include "codec_chain_has_slice.h"

#define CODEC_CHAIN_HAS_ENVELOPE_MIN_BYTES 1
#define CODEC_CHAIN_HAS_ENVELOPE_MAX_BYTES 2407

#ifndef SCE_OPTIONAL_BYTES_256
#define SCE_OPTIONAL_BYTES_256
#ifndef SCE_STATIC_BYTES_256
#define SCE_STATIC_BYTES_256
/* SCE Accepted Subset §2.15: a `bytes` of at most 256 bytes. */
typedef struct {
    uint8_t data[256];
    size_t len;
} sce_static_bytes_256_t;

static inline sce_static_bytes_256_t sce_static_bytes_256_of(sce_forge_bytes_view_t bytes) {
    sce_static_bytes_256_t value = { { 0 }, 0 };
    for (size_t i = 0; i < bytes.len && i < 256u; ++i) {
        value.data[i] = bytes.data[i];
    }
    value.len = bytes.len < 256u ? bytes.len : 256u;
    return value;
}
#endif
/* docs/adr/0055: a value of `sce_static_bytes_256_t` that may be absent. */
SCE_OPTIONAL_DECLARE_BYTES(256)
#endif

#ifndef CODEC_ZENOH_EXT_ENTRY_LIST_4
#define CODEC_ZENOH_EXT_ENTRY_LIST_4
/* A list of at most 4 entries of codec_zenoh_ext_entry_t. */
typedef struct {
    size_t len;
    codec_zenoh_ext_entry_t data[4];
} codec_zenoh_ext_entry_list_4_t;

/* The list of the `len` elements at `data`, which the build proved fit its bound. */
static inline codec_zenoh_ext_entry_list_4_t codec_zenoh_ext_entry_list_4_of(const codec_zenoh_ext_entry_t *data, size_t len) {
    codec_zenoh_ext_entry_list_4_t value = { .len = 0u };
    for (size_t i = 0u; i < len && i < 4u; ++i) {
        value.data[i] = data[i];
    }
    value.len = len < 4u ? len : 4u;
    return value;
}
#endif

#ifndef CODEC_CHAIN_HAS_SLICE_LIST_4
#define CODEC_CHAIN_HAS_SLICE_LIST_4
/* A list of at most 4 entries of codec_chain_has_slice_t. */
typedef struct {
    size_t len;
    codec_chain_has_slice_t data[4];
} codec_chain_has_slice_list_4_t;

/* The list of the `len` elements at `data`, which the build proved fit its bound. */
static inline codec_chain_has_slice_list_4_t codec_chain_has_slice_list_4_of(const codec_chain_has_slice_t *data, size_t len) {
    codec_chain_has_slice_list_4_t value = { .len = 0u };
    for (size_t i = 0u; i < len && i < 4u; ++i) {
        value.data[i] = data[i];
    }
    value.len = len < 4u ? len : 4u;
    return value;
}
#endif

/* The `extensions` chain of the `extensions_has_0x2` group of codec_chain_has_envelope_t, absent where
 * its gate leaves it out. */
SCE_OPTIONAL_DECLARE_NAMED(codec_chain_has_envelope_extensions_has_0x2_extensions_optional, codec_zenoh_ext_entry_list_4_t)

/* The arms of the `extensions_has_0x2` group of codec_chain_has_envelope_t (docs/adr/0065 §6 R4). */
typedef enum {
    CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_HAS0X2,
    CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_NOT_HAS0X2,
} codec_chain_has_envelope_extensions_has_0x2_kind_t;

/* The `extensions_has_0x2` group of codec_chain_has_envelope_t where `extensions.has(0x2)` holds: the members present
 * then. */
typedef struct {
    codec_zenoh_ext_entry_list_4_t extensions;
    codec_chain_has_slice_list_4_t slices;
} codec_chain_has_envelope_extensions_has_0x2_has0x2_t;

/* The `extensions_has_0x2` group of codec_chain_has_envelope_t where `extensions.has(0x2)` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_envelope_extensions_has_0x2_extensions_optional_t extensions;
    sce_static_bytes_256_t payload;
} codec_chain_has_envelope_extensions_has_0x2_not_has0x2_t;

/* The `extensions_has_0x2` group of codec_chain_has_envelope_t: the arm the value holds, which `kind`
 * names, each the members present while the gates hold its values
 * (docs/adr/0065 §6 R4). */
typedef struct {
    codec_chain_has_envelope_extensions_has_0x2_kind_t kind;
    union {
        codec_chain_has_envelope_extensions_has_0x2_has0x2_t has0x2;
        codec_chain_has_envelope_extensions_has_0x2_not_has0x2_t not_has0x2;
    } arm;
} codec_chain_has_envelope_extensions_has_0x2_t;


typedef struct {
    uint8_t header;
    codec_chain_has_envelope_extensions_has_0x2_t extensions_has_0x2;
} codec_chain_has_envelope_t;

/* Decode the next frame from `cursor`. Returns SCE_FORGE_CODEC_OK on
 * success and advances `cursor`; returns SCE_FORGE_CODEC_NEED_MORE_BYTES
 * (without advancing) when the cursor's tail is shorter than the
 * declared minimum frame (RFC §synth-5-B). VLE codecs may also
 * return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW. */
static inline sce_forge_codec_status_t codec_chain_has_envelope_decode(sce_forge_cursor_t *cursor, codec_chain_has_envelope_t *out) {
    /* A field or a body past what this node holds: the frame is read on,
     * judged as one that holds it would be, and the capacity is answered
     * once every other refusal has had its turn (docs/adr/0077 §7). */
    bool _over = false;
    (void)_over;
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
    /* The `extensions` chain, read whole before the `extensions_has_0x2` group it decides
     * is opened in the arm its entries select (docs/adr/0065 §6 R6). */
    codec_chain_has_envelope_extensions_has_0x2_extensions_optional_t _k_extensions;
    memset(&_k_extensions, 0, sizeof _k_extensions);
    memset(&out->extensions_has_0x2, 0, sizeof out->extensions_has_0x2);
    codec_chain_has_slice_list_4_t *_g_slices = NULL;
    sce_static_bytes_256_t *_g_payload = NULL;
    bool _has_extensions_2 = false;
    memset(&_k_extensions, 0, sizeof _k_extensions);
        if ((out->header & 0x80) != 0) {
            _k_extensions.present = true;
            bool _more = false;
            for (size_t _i = 0; _i < 4; ++_i) {
                sce_forge_codec_status_t _st = sce_forge_codec_note_capacity(codec_zenoh_ext_entry_decode(cursor, &_k_extensions.value.data[_k_extensions.value.len]), &_over);
                if (_st != SCE_FORGE_CODEC_OK) return _st;
                size_t _just = _k_extensions.value.len;
                _k_extensions.value.len++;
                _more = codec_zenoh_ext_entry_z(&_k_extensions.value.data[_just]);
                if ((uint64_t)(codec_zenoh_ext_entry_ext_id(&_k_extensions.value.data[_just])) == 2ULL) _has_extensions_2 = true;
                if (!_more) break;
            }
            if (_more && sce_forge_cursor_remaining(cursor) == 0) { return SCE_FORGE_CODEC_NEED_MORE_BYTES; }
            if (_more) { return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS; }
        }
    /* The `extensions_has_0x2` group in the arm the kinds of the `extensions` chain the
     * decode noted select (docs/adr/0065 §6 R6). */
    do {
    if ((_has_extensions_2)) {
        out->extensions_has_0x2.kind = CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_HAS0X2;
        out->extensions_has_0x2.arm.has0x2.extensions = _k_extensions.value;
        _g_slices = &out->extensions_has_0x2.arm.has0x2.slices;
        break;
    }
        out->extensions_has_0x2.kind = CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_NOT_HAS0X2;
        out->extensions_has_0x2.arm.not_has0x2.extensions = _k_extensions;
        _g_payload = &out->extensions_has_0x2.arm.not_has0x2.payload;
    } while (0);
    uint64_t _d_payload_len = 0;
    if (!_has_extensions_2) {
        uint64_t _v;
    {
        sce_forge_codec_status_t _vle_st = sce_forge_cursor_read_vle_u64(cursor, &_v);
        if (_vle_st != SCE_FORGE_CODEC_OK) return _vle_st;
    }
        _d_payload_len = _v;
    }
    if (!_has_extensions_2) {
        if (_d_payload_len > 256) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        size_t _n = (size_t)_d_payload_len;
        const uint8_t *raw = sce_forge_cursor_peek(cursor, _n);
        if (raw == NULL) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        memcpy(_g_payload->data, raw, _n);
        _g_payload->len = _n;
        if (!sce_forge_cursor_advance(cursor, _n)) return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    uint32_t _d_slice_count = 0;
    if (_has_extensions_2) {
        uint32_t _v;
    {
        sce_forge_codec_status_t _vle_st = sce_forge_cursor_read_vle_u32(cursor, &_v);
        if (_vle_st != SCE_FORGE_CODEC_OK) return _vle_st;
    }
        _d_slice_count = _v;
    }
    if (_has_extensions_2) {
        if (_d_slice_count > 4) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        size_t _n = (size_t)_d_slice_count;
        for (size_t _i = 0; _i < _n; ++_i) {
            sce_forge_codec_status_t _st = sce_forge_codec_note_capacity(codec_chain_has_slice_decode(cursor, &_g_slices->data[_i]), &_over);
            if (_st != SCE_FORGE_CODEC_OK) return _st;
        }
        _g_slices->len = _n;
    }
    if (_over) return SCE_FORGE_CODEC_CAPACITY_EXCEEDED;
    return SCE_FORGE_CODEC_OK;
}

/* The `extensions` element of codec_chain_has_envelope_t: a list of 1 to 4 entries of codec_zenoh_ext_entry_t,
 * walked where it is held, which outlives the list. A list is made by
 * codec_chain_has_envelope_extensions_list_make, which walks it once, counts its entries and refuses one
 * outside the bound, so every list holds it (docs/adr/0081 §2) and the
 * encode over a source writes its `count` entries, refusing nothing of
 * the count. */
typedef struct {
    const sce_forge_walk_t *walk;
    const void *ctx;
    const codec_zenoh_ext_entry_source_t *entry;
    size_t count;
} codec_chain_has_envelope_extensions_list_t;

/* Make `*out` the list `walk` presents over `ctx`, each entry a source of
 * codec_zenoh_ext_entry_t by `entry`: SCE_FORGE_CODEC_OK, or the refusal of a list
 * outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_envelope_extensions_list_make(codec_chain_has_envelope_extensions_list_t *out, const sce_forge_walk_t *walk, const void *ctx, const codec_zenoh_ext_entry_source_t *entry) {
    size_t count = 0;
    for (const void *at = walk->begin(ctx); at != NULL; at = walk->next(ctx, at)) {
        ++count;
        if (!sce_forge_length_within_bound(count, 4)) {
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

/* A list of codec_chain_has_envelope_extensions_list_t that may be absent: absent where the gate leaves the
 * element out. */
SCE_OPTIONAL_DECLARE_NAMED(codec_chain_has_envelope_extensions_list_optional, codec_chain_has_envelope_extensions_list_t)

/* The `slices` element of codec_chain_has_envelope_t: a list of 0 to 4 entries of codec_chain_has_slice_t,
 * walked where it is held, which outlives the list. A list is made by
 * codec_chain_has_envelope_slices_list_make, which walks it once, counts its entries and refuses one
 * outside the bound, so every list holds it (docs/adr/0081 §2) and the
 * encode over a source writes its `count` entries, refusing nothing of
 * the count. */
typedef struct {
    const sce_forge_walk_t *walk;
    const void *ctx;
    const codec_chain_has_slice_source_t *entry;
    size_t count;
} codec_chain_has_envelope_slices_list_t;

/* Make `*out` the list `walk` presents over `ctx`, each entry a source of
 * codec_chain_has_slice_t by `entry`: SCE_FORGE_CODEC_OK, or the refusal of a list
 * outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_envelope_slices_list_make(codec_chain_has_envelope_slices_list_t *out, const sce_forge_walk_t *walk, const void *ctx, const codec_chain_has_slice_source_t *entry) {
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

/* A list of codec_chain_has_envelope_slices_list_t that may be absent: absent where the gate leaves the
 * element out. */
SCE_OPTIONAL_DECLARE_NAMED(codec_chain_has_envelope_slices_list_optional, codec_chain_has_envelope_slices_list_t)

/* The `payload` element of codec_chain_has_envelope_t: a byte string of 0 to 256 bytes, viewed where it
 * is held, which outlives the view. A view is made by codec_chain_has_envelope_payload_bytes_make, which
 * refuses one outside the bound, so every view holds it (docs/adr/0081 §2)
 * and the encode over a source writes it whole, refusing nothing of it. */
typedef struct {
    const uint8_t *data;
    size_t len;
} codec_chain_has_envelope_payload_bytes_t;

/* Make `*out` a view of the `len` bytes at `data`: SCE_FORGE_CODEC_OK, or
 * the refusal of a byte string outside its bound, `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_envelope_payload_bytes_make(codec_chain_has_envelope_payload_bytes_t *out, const uint8_t *data, size_t len) {
    if (!sce_forge_length_within_bound(len, 256)) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    out->data = data;
    out->len = len;
    return SCE_FORGE_CODEC_OK;
}

/* A view of codec_chain_has_envelope_payload_bytes_t that may be absent: absent where the gate leaves the
 * element out. */
SCE_OPTIONAL_DECLARE_NAMED(codec_chain_has_envelope_payload_bytes_optional, codec_chain_has_envelope_payload_bytes_t)

/* The `extensions` chain a source of codec_chain_has_envelope_t presents in the `has0x2` arm of
 * its `extensions_has_0x2` group: the chain whole, holding an entry of each kind of 0x2 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_envelope_extensions_has_0x2_has0x2_extensions_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_envelope_extensions_list_t list;
} codec_chain_has_envelope_extensions_has_0x2_has0x2_extensions_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_envelope_extensions_has_0x2_has0x2_extensions_make(codec_chain_has_envelope_extensions_has_0x2_has0x2_extensions_ref_t *out, codec_chain_has_envelope_extensions_list_t list) {
    bool has_0x2 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((((uint64_t)list.entry->header(at)) >> 0) & 0xFull);
        if (kind == 0x2ull) {
            has_0x2 = true;
        }
    }
    if (!has_0x2) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `extensions` chain a source of codec_chain_has_envelope_t presents in the `not_has0x2` arm of
 * its `extensions_has_0x2` group: the chain whole, holding none of 0x2 (docs/adr/0065 §6 R6b).
 * It is made by codec_chain_has_envelope_extensions_has_0x2_not_has0x2_extensions_make, which refuses a chain that does not, so the
 * arm and the chain the encode writes agree. */
typedef struct {
    codec_chain_has_envelope_extensions_list_t list;
} codec_chain_has_envelope_extensions_has_0x2_not_has0x2_extensions_ref_t;

/* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,
 * `*out` then as it was. */
static inline sce_forge_codec_status_t codec_chain_has_envelope_extensions_has_0x2_not_has0x2_extensions_make(codec_chain_has_envelope_extensions_has_0x2_not_has0x2_extensions_ref_t *out, codec_chain_has_envelope_extensions_list_t list) {
    bool has_0x2 = false;
    for (const void *at = list.walk->begin(list.ctx); at != NULL; at = list.walk->next(list.ctx, at)) {
        const uint64_t kind = ((((uint64_t)list.entry->header(at)) >> 0) & 0xFull);
        if (kind == 0x2ull) {
            has_0x2 = true;
        }
    }
    if (has_0x2) {
        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
    }
    out->list = list;
    return SCE_FORGE_CODEC_OK;
}

/* The `extensions` chain of codec_chain_has_envelope_extensions_has_0x2_not_has0x2_extensions_ref_t, absent where its gate leaves
 * it out. */
SCE_OPTIONAL_DECLARE_NAMED(codec_chain_has_envelope_extensions_has_0x2_not_has0x2_extensions_ref_optional, codec_chain_has_envelope_extensions_has_0x2_not_has0x2_extensions_ref_t)

/* The `extensions_has_0x2` group a source of codec_chain_has_envelope_t presents where `extensions.has(0x2)` holds: the members present
 * then. */
typedef struct {
    codec_chain_has_envelope_extensions_has_0x2_has0x2_extensions_ref_t extensions;
    codec_chain_has_envelope_slices_list_t slices;
} codec_chain_has_envelope_extensions_has_0x2_has0x2_ref_t;

/* The `extensions_has_0x2` group a source of codec_chain_has_envelope_t presents where `extensions.has(0x2)` does not hold: the members present
 * then. */
typedef struct {
    codec_chain_has_envelope_extensions_has_0x2_not_has0x2_extensions_ref_optional_t extensions;
    codec_chain_has_envelope_payload_bytes_t payload;
} codec_chain_has_envelope_extensions_has_0x2_not_has0x2_ref_t;

/* The `extensions_has_0x2` group a source of codec_chain_has_envelope_t presents: the arm the value holds, which `kind`
 * names, each the members present while the gates hold its values
 * (docs/adr/0065 §6 R4). */
typedef struct {
    codec_chain_has_envelope_extensions_has_0x2_kind_t kind;
    union {
        codec_chain_has_envelope_extensions_has_0x2_has0x2_ref_t has0x2;
        codec_chain_has_envelope_extensions_has_0x2_not_has0x2_ref_t not_has0x2;
    } arm;
} codec_chain_has_envelope_extensions_has_0x2_ref_t;

/* The elements a value of codec_chain_has_envelope_t presents, which its encode reads
 * (docs/adr/0081 §2): one function for each, handed the context the
 * table is passed with. A value of codec_chain_has_envelope_t is a source by the table
 * codec_chain_has_envelope_value_source() answers, its context the value; any other type
 * that presents the elements is one by a table of its own. The encode
 * derives every other element of the frame. */
typedef struct {
    uint8_t (*header)(const void *ctx);
    codec_chain_has_envelope_extensions_has_0x2_ref_t (*extensions_has_0x2)(const void *ctx);
} codec_chain_has_envelope_source_t;

/* A source of codec_chain_has_envelope_t: the table of its elements and the context the
 * table is handed, as a codec that holds one presents it to its encode. */
typedef struct {
    const codec_chain_has_envelope_source_t *table;
    const void *ctx;
} codec_chain_has_envelope_source_ref_t;

/* A source of codec_chain_has_envelope_t that may be absent. */
SCE_OPTIONAL_DECLARE_NAMED(codec_chain_has_envelope_source_ref_optional, codec_chain_has_envelope_source_ref_t)

/* The `header` of the codec_chain_has_envelope_t at `ctx`. */
static inline uint8_t codec_chain_has_envelope_field_header(const void *ctx) {
    return ((const codec_chain_has_envelope_t *)ctx)->header;
}

/* The first entry of the `extensions` of the `extensions_has_0x2` group of the
 * codec_chain_has_envelope_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_extensions_begin(const void *ctx) {
    const codec_chain_has_envelope_t *self = (const codec_chain_has_envelope_t *)ctx;
    return self->extensions_has_0x2.arm.has0x2.extensions.len > 0u ? (const void *)&self->extensions_has_0x2.arm.has0x2.extensions.data[0] : NULL;
}

/* The entry after `entry` of the `extensions` of the `extensions_has_0x2` group of
 * the codec_chain_has_envelope_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_extensions_next(const void *ctx, const void *entry) {
    const codec_chain_has_envelope_t *self = (const codec_chain_has_envelope_t *)ctx;
    const codec_zenoh_ext_entry_t *at = (const codec_zenoh_ext_entry_t *)entry + 1;
    return at < self->extensions_has_0x2.arm.has0x2.extensions.data + self->extensions_has_0x2.arm.has0x2.extensions.len ? (const void *)at : NULL;
}

/* The first entry of the `slices` of the `extensions_has_0x2` group of the
 * codec_chain_has_envelope_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_slices_begin(const void *ctx) {
    const codec_chain_has_envelope_t *self = (const codec_chain_has_envelope_t *)ctx;
    return self->extensions_has_0x2.arm.has0x2.slices.len > 0u ? (const void *)&self->extensions_has_0x2.arm.has0x2.slices.data[0] : NULL;
}

/* The entry after `entry` of the `slices` of the `extensions_has_0x2` group of
 * the codec_chain_has_envelope_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_slices_next(const void *ctx, const void *entry) {
    const codec_chain_has_envelope_t *self = (const codec_chain_has_envelope_t *)ctx;
    const codec_chain_has_slice_t *at = (const codec_chain_has_slice_t *)entry + 1;
    return at < self->extensions_has_0x2.arm.has0x2.slices.data + self->extensions_has_0x2.arm.has0x2.slices.len ? (const void *)at : NULL;
}

/* The first entry of the `extensions` of the `extensions_has_0x2` group of the
 * codec_chain_has_envelope_t at `ctx`, or NULL where it holds none. */
static inline const void *codec_chain_has_envelope_walk_extensions_has_0x2_not_has0x2_extensions_begin(const void *ctx) {
    const codec_chain_has_envelope_t *self = (const codec_chain_has_envelope_t *)ctx;
    return self->extensions_has_0x2.arm.not_has0x2.extensions.value.len > 0u ? (const void *)&self->extensions_has_0x2.arm.not_has0x2.extensions.value.data[0] : NULL;
}

/* The entry after `entry` of the `extensions` of the `extensions_has_0x2` group of
 * the codec_chain_has_envelope_t at `ctx`, or NULL where `entry` is its last. */
static inline const void *codec_chain_has_envelope_walk_extensions_has_0x2_not_has0x2_extensions_next(const void *ctx, const void *entry) {
    const codec_chain_has_envelope_t *self = (const codec_chain_has_envelope_t *)ctx;
    const codec_zenoh_ext_entry_t *at = (const codec_zenoh_ext_entry_t *)entry + 1;
    return at < self->extensions_has_0x2.arm.not_has0x2.extensions.value.data + self->extensions_has_0x2.arm.not_has0x2.extensions.value.len ? (const void *)at : NULL;
}

/* The `extensions_has_0x2` group of the codec_chain_has_envelope_t at `ctx`, each member presented
 * where the value holds it. */
static inline codec_chain_has_envelope_extensions_has_0x2_ref_t codec_chain_has_envelope_field_extensions_has_0x2(const void *ctx) {
    static const sce_forge_walk_t codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_extensions_walk = {
        codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_extensions_begin,
        codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_extensions_next,
    };
    static const sce_forge_walk_t codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_slices_walk = {
        codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_slices_begin,
        codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_slices_next,
    };
    static const sce_forge_walk_t codec_chain_has_envelope_walk_extensions_has_0x2_not_has0x2_extensions_walk = {
        codec_chain_has_envelope_walk_extensions_has_0x2_not_has0x2_extensions_begin,
        codec_chain_has_envelope_walk_extensions_has_0x2_not_has0x2_extensions_next,
    };
    const codec_chain_has_envelope_t *self = (const codec_chain_has_envelope_t *)ctx;
    codec_chain_has_envelope_extensions_has_0x2_ref_t ref;
    memset(&ref, 0, sizeof ref);
    ref.kind = self->extensions_has_0x2.kind;
    if (self->extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_HAS0X2) {
        ref.arm.has0x2.extensions.list.walk = &codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_extensions_walk;
        ref.arm.has0x2.extensions.list.ctx = ctx;
        ref.arm.has0x2.extensions.list.entry = codec_zenoh_ext_entry_value_source();
        ref.arm.has0x2.extensions.list.count = self->extensions_has_0x2.arm.has0x2.extensions.len;
        ref.arm.has0x2.slices.walk = &codec_chain_has_envelope_walk_extensions_has_0x2_has0x2_slices_walk;
        ref.arm.has0x2.slices.ctx = ctx;
        ref.arm.has0x2.slices.entry = codec_chain_has_slice_value_source();
        ref.arm.has0x2.slices.count = self->extensions_has_0x2.arm.has0x2.slices.len;
    }
    if (self->extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_NOT_HAS0X2) {
        if (self->extensions_has_0x2.arm.not_has0x2.extensions.present) {
            ref.arm.not_has0x2.extensions.present = true;
            ref.arm.not_has0x2.extensions.value.list.walk = &codec_chain_has_envelope_walk_extensions_has_0x2_not_has0x2_extensions_walk;
            ref.arm.not_has0x2.extensions.value.list.ctx = ctx;
            ref.arm.not_has0x2.extensions.value.list.entry = codec_zenoh_ext_entry_value_source();
            ref.arm.not_has0x2.extensions.value.list.count = self->extensions_has_0x2.arm.not_has0x2.extensions.value.len;
        }
        ref.arm.not_has0x2.payload.data = self->extensions_has_0x2.arm.not_has0x2.payload.data;
        ref.arm.not_has0x2.payload.len = self->extensions_has_0x2.arm.not_has0x2.payload.len;
    }
    return ref;
}

/* The table that presents a value of codec_chain_has_envelope_t as a source of it, its
 * context a `const codec_chain_has_envelope_t *`. One table for every value, in read-only
 * memory. */
static inline const codec_chain_has_envelope_source_t *codec_chain_has_envelope_value_source(void) {
    static const codec_chain_has_envelope_source_t table = {
        codec_chain_has_envelope_field_header,
        codec_chain_has_envelope_field_extensions_has_0x2,
    };
    return &table;
}

/* Write the source `src` presents over `ctx` into `w`, each element read
 * once and written where the codec's encode plan lays it out
 * (docs/adr/0081). It refuses no value: it returns SCE_FORGE_CODEC_OK, or
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW where `w` has no room left. */
static inline sce_forge_codec_status_t codec_chain_has_envelope_encode_source(const codec_chain_has_envelope_source_t *src, const void *ctx, sce_forge_writer_t *w) {
    const uint8_t _e_header = src->header(ctx);
    const codec_chain_has_envelope_extensions_has_0x2_ref_t _e_extensions_has_0x2 = src->extensions_has_0x2(ctx);
    const codec_chain_has_envelope_extensions_list_optional_t _e_extensions = (_e_extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_HAS0X2 ? codec_chain_has_envelope_extensions_list_optional_some(_e_extensions_has_0x2.arm.has0x2.extensions.list) : (_e_extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_NOT_HAS0X2 ? (_e_extensions_has_0x2.arm.not_has0x2.extensions.present ? codec_chain_has_envelope_extensions_list_optional_some(_e_extensions_has_0x2.arm.not_has0x2.extensions.value.list) : codec_chain_has_envelope_extensions_list_optional_none()) : codec_chain_has_envelope_extensions_list_optional_none()));
    const codec_chain_has_envelope_slices_list_optional_t _e_slices = (_e_extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_HAS0X2 ? codec_chain_has_envelope_slices_list_optional_some(_e_extensions_has_0x2.arm.has0x2.slices) : codec_chain_has_envelope_slices_list_optional_none());
    const codec_chain_has_envelope_payload_bytes_optional_t _e_payload = (_e_extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_NOT_HAS0X2 ? codec_chain_has_envelope_payload_bytes_optional_some(_e_extensions_has_0x2.arm.not_has0x2.payload) : codec_chain_has_envelope_payload_bytes_optional_none());
    const uint64_t _d_payload_len = _e_payload.present ? (uint64_t)(_e_payload.value.len) : (uint64_t)0;
    const uint32_t _d_slice_count = _e_slices.present ? (uint32_t)(_e_slices.value.count) : (uint32_t)0;
    uint64_t _f_header = (uint64_t)_e_header;
    _f_header = (_f_header & ~0x80ull) | ((uint64_t)(_e_extensions.present) << 7);
    const uint8_t _c_header = (uint8_t)_f_header;
    SCE_FORGE_TRY_WRITE(sce_forge_writer_write_u8(w, _c_header));
    if (_e_extensions.present) {
        {
            const void *_at = _e_extensions.value.walk->begin(_e_extensions.value.ctx);
            for (size_t _i = 0; _i < _e_extensions.value.count && _at != NULL; ++_i) {
                codec_zenoh_ext_entry_overrides_t _o = codec_zenoh_ext_entry_overrides_none();
                _o.header_z = sce_optional_bool_some(_i + 1u < _e_extensions.value.count);
                SCE_FORGE_TRY_WRITE(codec_zenoh_ext_entry_encode_source_overriding(_e_extensions.value.entry, _at, w, _o));
                _at = _e_extensions.value.walk->next(_e_extensions.value.ctx, _at);
            }
        }
    }
    if (!(_e_extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_HAS0X2)) {
        SCE_FORGE_TRY_WRITE(sce_forge_writer_write_vle_u64(w, (uint64_t)(_d_payload_len)));
    }
    if (_e_payload.present) {
        SCE_FORGE_TRY_WRITE(sce_forge_writer_write_bytes(w, _e_payload.value.data, _e_payload.value.len));
    }
    if ((_e_extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_HAS0X2)) {
        SCE_FORGE_TRY_WRITE(sce_forge_writer_write_vle_u32(w, (uint32_t)(_d_slice_count)));
    }
    if (_e_slices.present) {
        {
            const void *_at = _e_slices.value.walk->begin(_e_slices.value.ctx);
            for (size_t _i = 0; _i < _e_slices.value.count && _at != NULL; ++_i) {
                SCE_FORGE_TRY_WRITE(codec_chain_has_slice_encode_source(_e_slices.value.entry, _at, w));
                _at = _e_slices.value.walk->next(_e_slices.value.ctx, _at);
            }
        }
    }
    return SCE_FORGE_CODEC_OK;
}

/* Whether `self` is a value of codec_chain_has_envelope_t: SCE_FORGE_CODEC_OK, or the
 * refusal of an array past the bound of its element's view or list or of a
 * text no UTF-8 holds, in it or in a body or an entry it holds
 * (docs/adr/0081 §2). */
static inline sce_forge_codec_status_t codec_chain_has_envelope_check_value(const codec_chain_has_envelope_t *self) {
    if (self->extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_HAS0X2) {
        if (!sce_forge_length_within_bound(self->extensions_has_0x2.arm.has0x2.extensions.len, 4)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        if (self->extensions_has_0x2.arm.has0x2.extensions.len < 1u) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
        for (size_t _i = 0; _i < self->extensions_has_0x2.arm.has0x2.extensions.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_zenoh_ext_entry_check_value(&self->extensions_has_0x2.arm.has0x2.extensions.data[_i]));
        }
        bool _has_0x2 = false;
        for (size_t _i = 0; _i < self->extensions_has_0x2.arm.has0x2.extensions.len; ++_i) {
            if (((((uint64_t)codec_zenoh_ext_entry_value_source()->header(&self->extensions_has_0x2.arm.has0x2.extensions.data[_i])) >> 0) & 0xFull) == 0x2ull) {
                _has_0x2 = true;
            }
        }
        if (!_has_0x2) {
            return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
        }
        if (!sce_forge_length_within_bound(self->extensions_has_0x2.arm.has0x2.slices.len, 4)) {
            return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
        }
        for (size_t _i = 0; _i < self->extensions_has_0x2.arm.has0x2.slices.len; ++_i) {
            SCE_FORGE_TRY_WRITE(codec_chain_has_slice_check_value(&self->extensions_has_0x2.arm.has0x2.slices.data[_i]));
        }
    }
    if (self->extensions_has_0x2.kind == CODEC_CHAIN_HAS_ENVELOPE_EXTENSIONS_HAS_0X2_NOT_HAS0X2) {
        if (self->extensions_has_0x2.arm.not_has0x2.extensions.present) {
            if (!sce_forge_length_within_bound(self->extensions_has_0x2.arm.not_has0x2.extensions.value.len, 4)) {
                return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;
            }
            if (self->extensions_has_0x2.arm.not_has0x2.extensions.value.len < 1u) {
                return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
            }
            for (size_t _i = 0; _i < self->extensions_has_0x2.arm.not_has0x2.extensions.value.len; ++_i) {
                SCE_FORGE_TRY_WRITE(codec_zenoh_ext_entry_check_value(&self->extensions_has_0x2.arm.not_has0x2.extensions.value.data[_i]));
            }
            bool _has_0x2 = false;
            for (size_t _i = 0; _i < self->extensions_has_0x2.arm.not_has0x2.extensions.value.len; ++_i) {
                if (((((uint64_t)codec_zenoh_ext_entry_value_source()->header(&self->extensions_has_0x2.arm.not_has0x2.extensions.value.data[_i])) >> 0) & 0xFull) == 0x2ull) {
                    _has_0x2 = true;
                }
            }
            if (_has_0x2) {
                return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;
            }
        }
        if (!sce_forge_length_within_bound(self->extensions_has_0x2.arm.not_has0x2.payload.len, 256)) {
            return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
        }
    }
    return SCE_FORGE_CODEC_OK;
}

/* RFC §synth-5-B encode-side primary: write `*self` into the caller-
 * owned `*w` writer. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when the writer ran out of capacity.
 * Callers either pre-reserve CODEC_CHAIN_HAS_ENVELOPE_MAX_BYTES bytes and use
 * `codec_chain_has_envelope_encode_to_buf` (below), or run the writer themselves
 * for coalesced-send paths. It takes the flag inputs the value does not
 * say: a codec printed from its plan reads the others off the value
 * (docs/adr/0065 §6 R4a), and any other takes every input. */
static inline sce_forge_codec_status_t codec_chain_has_envelope_encode(const codec_chain_has_envelope_t *self, sce_forge_writer_t *w) {
    /* The value within its bounds before the first byte (docs/adr/0081 §2). */
    SCE_FORGE_TRY_WRITE(codec_chain_has_envelope_check_value(self));
    return codec_chain_has_envelope_encode_source(codec_chain_has_envelope_value_source(), self, w);
}

/* Heap-free convenience facade: wrap the caller-owned `buf` + `cap`
 * in a writer, run the primary encode, and report the resulting byte
 * count via `*out_len`. Returns SCE_FORGE_CODEC_OK on success;
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when `cap < CODEC_CHAIN_HAS_ENVELOPE_MAX_BYTES`
 * was insufficient for this codec's wire bytes. Worst-case bound is
 * `CODEC_CHAIN_HAS_ENVELOPE_MAX_BYTES` — callers sizing `buf` accordingly never
 * see overflow. */
static inline sce_forge_codec_status_t codec_chain_has_envelope_encode_to_buf(const codec_chain_has_envelope_t *self, uint8_t *buf, size_t cap, size_t *out_len) {
    sce_forge_writer_t _w = sce_forge_writer_init_buf(buf, cap);
    sce_forge_codec_status_t _st = codec_chain_has_envelope_encode(self, &_w);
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
static inline uint8_t codec_chain_has_envelope_kind(const codec_chain_has_envelope_t *self) {
    return (uint8_t)((self->header >> 0) & (uint8_t)0x1F);
}

static inline void codec_chain_has_envelope_set_kind(codec_chain_has_envelope_t *self, uint8_t v) {
    const uint8_t _shifted_mask = (uint8_t)((uint8_t)0x1F << 0);
    const uint8_t _val = (uint8_t)(((uint8_t)v & (uint8_t)0x1F) << 0);
    self->header = (uint8_t)((self->header & (uint8_t)~_shifted_mask) | _val);
}


static inline bool codec_chain_has_envelope_e(const codec_chain_has_envelope_t *self) {
    return (self->header & 0x80) != 0;
}

static inline void codec_chain_has_envelope_set_e(codec_chain_has_envelope_t *self, bool v) {
    if (v) {
        self->header = (uint8_t)(self->header | 0x80);
    } else {
        self->header = (uint8_t)(self->header & (uint8_t)(~(uint8_t)0x80));
    }
}

#endif  /* SCE_C_GENERATED_CODEC_CHAIN_HAS_ENVELOPE_H */
