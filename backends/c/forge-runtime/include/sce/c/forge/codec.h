/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael */

/*
 * SCE Forge — codec cursor + typed error contract (C11).
 *
 * Mirrors the Rust reference at `backends/rust/forge-runtime/src/codec.rs`
 * and the C++ header at `backends/cpp/forge-runtime/include/sce/forge/codec.h`.
 * RFC §synth-5-B pins a per-language cursor + need-more-bytes
 * contract on decode so a truncated input never aborts — the caller
 * resumes after additional bytes arrive (DMA boundary, fragmented
 * network read).
 *
 * The read side provides the cursor primitives (sce_forge_cursor_peek
 * + advance + remaining) plus the VLE readers. The encode side
 * provides `sce_forge_writer_t` + SCE_FORGE_CODEC_BUFFER_OVERFLOW:
 * `sce_forge_writer_init_buf` wraps a caller-owned buffer + capacity,
 * raises BUFFER_OVERFLOW when a write would exceed the cap.
 *
 * C11 runtime intentionally has no heap-backed writer variant — the
 * MCU + AP targets share the no-alloc primary contract. Callers
 * needing dynamic sizing should
 * pre-reserve `{NAME}_MAX_ENCODED_BYTES` (per-codec macro) on the
 * stack or in a static arena and run `{name}_encode_to_buf` over it.
 */

#ifndef SCE_C_FORGE_CODEC_H
#define SCE_C_FORGE_CODEC_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/text.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Typed decode error. The variant primitive has no typed UnknownVariantTag —
 * RFC §synth-5-B requires <sce:default> when arms don't exhaust the tag
 * domain (build-time codec/variant-arm-unreachable otherwise), so the default
 * arm catches every tag the document does not name. A tag the document names
 * whose arm this build leaves out is another fact, refused as
 * SCE_FORGE_CODEC_VARIANT_ARM_NOT_BUILT (docs/adr/0072). */
typedef enum {
    SCE_FORGE_CODEC_OK = 0,
    SCE_FORGE_CODEC_NEED_MORE_BYTES = 1,
    /* A vle_u<N> field's continuation chain implies a value wider than
     * the declared type. RFC §synth-5-B `codec/vle-width-overflow`. */
    SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW = 2,
    /* 3 is retired: a chain past its depth is TOO_MANY_ELEMENTS and a chain
     * past its capacity CAPACITY_EXCEEDED (docs/adr/0077 §7). */
    /* RFC §synth-5-B string primitive: the byte slice declared
     * `sce:type="string"` was not well-formed UTF-8. Mirrors the typed
     * `CodecError::InvalidUtf8` every other runtime's decode answers
     * (docs/adr/0099, amendment of 2026-11-16) — the C11 enum return is
     * uniform across every codec so adding the variant does not change
     * per-codec signatures. */
    SCE_FORGE_CODEC_INVALID_UTF8 = 4,
    /* RFC §synth-5-B encode-side counterpart to NEED_MORE_BYTES: the
     * destination writer reported insufficient remaining capacity for
     * the next write. Only the bounded `sce_forge_writer_t`
     * (caller-owned buf + cap) can raise this; C11 has no heap-backed
     * variant per the runtime's no-alloc primary contract. Codec
     * authors pre-reserve `{NAME}_MAX_ENCODED_BYTES` for the codec
     * being emitted, so a sized buffer never produces this status. */
    SCE_FORGE_CODEC_BUFFER_OVERFLOW = 5,
    /* An enum-typed field carried a value its declared set does not
     * hold. sce:strict-variants="true" (the default) closes the set, so
     * a carrier value outside it is not a value of that type and the
     * frame does not decode. An open set carries every value of its
     * carrier and never raises this. Mirrors the typed
     * `CodecError::UndeclaredEnumValue` every other runtime's decode
     * answers. */
    SCE_FORGE_CODEC_UNDECLARED_ENUM_VALUE = 6,
    /* An `sce:encoding="cbor"` codec (SCE_FORGE.md §4.6.1) read an item that
     * is not well-formed (RFC 8949 Appendix F: a reserved head, a break code
     * where an item stands, a two-byte simple value below 32), or one of
     * indefinite length, which the codec's profile of definite lengths does
     * not hold (docs/adr/0101 §3.1). The CBOR statuses mirror the typed
     * `CodecError::Cbor*` of Rust and `codec.ErrCbor*` of Go. */
    SCE_FORGE_CODEC_CBOR_MALFORMED = 7,
    /* A CBOR map lacks an entry of a bare type, one that is not `optional<T>`. */
    SCE_FORGE_CODEC_CBOR_REQUIRED_KEY_MISSING = 8,
    /* A CBOR byte string is not its entry's exact `sce:length`. */
    SCE_FORGE_CODEC_CBOR_WRONG_LENGTH = 9,
    /* An unknown CBOR entry's value nests deeper than the skip admits. */
    SCE_FORGE_CODEC_CBOR_TOO_DEEP = 10,
    /* A CBOR value does not fit its entry's type or `sce:max-size`. */
    SCE_FORGE_CODEC_CBOR_OUT_OF_RANGE = 11,
    /* An `sce:encoding="content-line"` component has a line, a parameter or an
     * `END:` the grammar does not admit (SCE_FORGE.md §4.6.4). The six line
     * statuses mirror the typed `CodecError::Line*` of Rust and
     * `codec.ErrLine*` of Go. */
    SCE_FORGE_CODEC_LINE_MALFORMED = 12,
    /* A content-line component lacks a property or parameter of a bare type,
     * one that is not `optional<T>`; on encode, a parameter was given without
     * the property it belongs to. */
    SCE_FORGE_CODEC_LINE_REQUIRED_MISSING = 13,
    /* A content-line property that holds one value occurred twice, a
     * parameter was given twice in one line, or a list passed its
     * `sce:max-count`. */
    SCE_FORGE_CODEC_LINE_TOO_MANY = 14,
    /* A content-line value passed its `sce:max-size`. */
    SCE_FORGE_CODEC_LINE_TOO_LONG = 15,
    /* A content-line TEXT carried an escape other than `\\`, `\;`, `\,`, `\n`
     * and `\N`. */
    SCE_FORGE_CODEC_LINE_BAD_ESCAPE = 16,
    /* A content-line value its entry cannot hold: a control character, invalid
     * UTF-8, an integer or `bool` out of its type, a parameter of more values
     * than one, a `"` in a parameter value. */
    SCE_FORGE_CODEC_LINE_BAD_VALUE = 17,
    /* On encode, a field gated by `sce:present-if` on a predicate the codec cannot
     * derive (a chain-membership test, a flag input the caller gives, a disjunction,
     * a flag wider than one bit) is given where the predicate says it is not on the
     * wire, or left out where it is: two contradictory descriptions of one wire.
     * Nothing is written. Mirrors the
     * typed `CodecError::PresentIfMismatch` of Rust and `codec.ErrPresentIfMismatch`
     * of Go. */
    SCE_FORGE_CODEC_PRESENT_IF_MISMATCH = 18,
    /* A byte string's or a text's length outside its bound: the declared
     * `sce:max-size` intersected with what its length field can say after its
     * `sce:length-arith` (docs/adr/0077 §1). On decode, the length the frame
     * says is outside it, judged before the frame's own length, so such a frame
     * is refused and never waited on; on encode, the member holds more than its
     * array, and nothing is written. A list made of fewer entries than the
     * fewest it holds, one for a chain closed by an entry flag (docs/adr/0065 §6
     * R7), is refused by its maker with this status too. Mirrors the typed
     * `CodecError::LengthOutOfRange` of Rust, `codec.ErrLengthOutOfRange` of Go
     * and `LengthOutOfRange` of Python. */
    SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE = 19,
    /* On decode, the frame's variant tag names an arm the document declares
     * under a build feature this build leaves out (`<sce:arm feature=...>`,
     * whose SCE_FEATURE_<NAME> macro is 0). Its body is not compiled, so the
     * frame is refused rather than read as another arm's body (docs/adr/0072).
     * Mirrors the typed `CodecError::VariantArmNotBuilt` of Rust. */
    SCE_FORGE_CODEC_VARIANT_ARM_NOT_BUILT = 20,
    /* A list's count past its bound, its declared `max-count` (docs/adr/0077 §1).
     * On decode, a count the frame says past it, or an entry past it in a list
     * read to the end of the frame, refused before that entry is read; on encode,
     * the member holds more entries than its array, and nothing is written.
     * Mirrors the typed `CodecError::TooManyElements` of Rust,
     * `codec.ErrTooManyElements` of Go and `TooManyElements` of Python. */
    SCE_FORGE_CODEC_TOO_MANY_ELEMENTS = 21,
    /* A value inside its field's bound and past the array that holds it: the
     * capacity the deployment gave the field (docs/adr/0077 §7). The frame is
     * well formed and this node cannot store it. Mirrors the typed
     * `CodecError::CapacityExceeded` of Rust; the backends whose containers
     * grow have no such refusal. */
    SCE_FORGE_CODEC_CAPACITY_EXCEEDED = 22,
    /* A CBOR codec read an item of a major type, a simple value or a tag the
     * type at that place does not take: a text where a number stands, a
     * negative integer where an unsigned type stands, `null` where no list's
     * optional element stands, a tagged item, a top-level key that is not an
     * unsigned integer, a record's or a union's key that is not a text
     * (docs/adr/0101 §3.3). */
    SCE_FORGE_CODEC_CBOR_WRONG_TYPE = 23,
    /* A CBOR map held one of its declared keys twice (RFC 8949 §5.6). */
    SCE_FORGE_CODEC_CBOR_DUPLICATE_KEY = 24,
    /* A CBOR union's one key names none of its cases. */
    SCE_FORGE_CODEC_CBOR_UNKNOWN_VARIANT = 25,
    /* A CBOR union's map held no entry, or more than one. */
    SCE_FORGE_CODEC_CBOR_UNION_ENTRIES = 26,
    /* Encode-side: the source presents elements no frame holds together, such
     * as two measures of one derived length that say different numbers, or a
     * length a value states beside content of another length (docs/adr/0058
     * §1, docs/adr/0081 §3). Nothing is written. Mirrors the typed
     * `CodecError::InconsistentSource` every other runtime's encode answers
     * (`codec.ErrInconsistentSource` of Go). Its value follows the CBOR
     * statuses, which took the numbers after CAPACITY_EXCEEDED first. */
    SCE_FORGE_CODEC_INCONSISTENT_SOURCE = 27,
    /* On decode, the frame holds another value than the one its codec's
     * document fixes, whole in a field (`sce:fixed`) or in a flag of a carrier
     * (`fixed`): it is not a frame of the codec (docs/adr/0100 §3). The encode
     * writes the value from the declaration whatever its source presents, so
     * no value of the codec encodes to such a frame, and the value's struct
     * holds no member of a field fixed whole. Mirrors the typed
     * `CodecError::FixedValueMismatch` of Rust. */
    SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH = 28,
    /* On a participant's read (`sce_forge_admission_t` on the cursor,
     * docs/adr/0229), an entry of a chain that states which entries it admits
     * refused by the admission set the read is judged by (docs/adr/0173
     * decision 5, docs/adr/0199): the entry and why are in the admission's
     * `refused`. An observer's read, whose cursor holds no admission, never
     * answers it. Mirrors the typed `CodecError::ChainEntryRefused` of Rust. */
    SCE_FORGE_CODEC_CHAIN_ENTRY_REFUSED = 29,
    /* An integer field holds a value outside the range its codec's document
     * states for it (`sce:range`, docs/adr/0100 §6), each end of which is a
     * value the field may hold: on decode the frame is not a frame of the
     * codec, and on encode the value is refused before the first byte is
     * written. An encode refuses with it, too, a number the bits of its field
     * do not hold, the field having fewer of them than its type
     * (docs/adr/0095, amendment of 2026-12-25), which no decode reads.
     * Mirrors the typed `CodecError::ValueOutOfRange` of Rust. */
    SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE = 30,
    /* A byte string the document states holds a byte that is not zero
     * (`sce:nonzero`, docs/adr/0100 §6) holds none, an empty one among them
     * (`sce_forge_all_zero`): on decode the frame is not a frame of the codec,
     * and on encode the value is refused before the first byte is written.
     * Mirrors the typed `CodecError::BytesAllZero` of Rust. */
    SCE_FORGE_CODEC_BYTES_ALL_ZERO = 31,
    /* Encode-side (docs/adr/0102, amendment of 2026-12-22): the value places a
     * body or an entry of a list whose read ends only at the end of the frame
     * before another read: an entry of a list or a chain but its last, or a
     * body or a list a read follows. Its octets would decode to another value,
     * so no frame carries it. Refused before the first byte is written.
     * Mirrors the typed `CodecError::ReadToEndNotLast` of Rust. */
    SCE_FORGE_CODEC_READ_TO_END_NOT_LAST = 32,
} sce_forge_codec_status_t;

/* A refusal of a node's capacity, noted in `*over`, and every other status as
 * it is. A storing decode is a store after a parse (docs/adr/0077 §7): past
 * what it holds it reads the frame on, judging it as a decode that stores
 * nothing would, and answers SCE_FORGE_CODEC_CAPACITY_EXCEEDED once every
 * other refusal has had its turn, so this node and one that holds more give a
 * frame the same answer where both refuse it. */
static inline sce_forge_codec_status_t sce_forge_codec_note_capacity(sce_forge_codec_status_t s, bool *over) {
    if (s == SCE_FORGE_CODEC_CAPACITY_EXCEEDED) {
        *over = true;
        return SCE_FORGE_CODEC_OK;
    }
    return s;
}

/* Hold the `n` bytes at `src` in `dst`, which holds `capacity` bytes, and
 * answer how many are held: all of them, or none where they do not fit, the
 * capacity then noted in `*over` and the frame read on past them (docs/adr/0077
 * §7). The caller has judged the bytes as the frame's own rules judge them. */
static inline size_t sce_forge_codec_hold(void *dst, size_t capacity, const uint8_t *src, size_t n, bool *over) {
    if (n > capacity) {
        *over = true;
        return 0;
    }
    if (n > 0U) {
        memcpy(dst, src, n);
    }
    return n;
}

/* Read-only cursor over a borrowed input buffer. Decode bodies bind a
 * cursor at the call site, peek the minimum frame, then advance after
 * the construction succeeds.
 *
 * Fields are exposed by name (not opaque) so the generated decode
 * bodies can `cursor->data + cursor->pos` for positional reads at
 * fixed offsets without an accessor call per field. */
/* The admission a participant's read judges the chains it reads by
 * (docs/adr/0229), declared below. */
struct sce_forge_admission;

typedef struct {
    const uint8_t *data;
    size_t len;
    size_t pos;
    /* The admission the read judges each chain that states which entries it
     * admits by, a participant's read (docs/adr/0173 decision 5,
     * docs/adr/0229); NULL for an observer's read, which judges nothing and
     * reads every frame whole. A cursor a decode makes over a part of the
     * frame inherits it (`sce_forge_cursor_part`), so one read judges every
     * chain it reads, nested ones included. */
    struct sce_forge_admission *admission;
} sce_forge_cursor_t;

static inline sce_forge_cursor_t sce_forge_cursor_init(const uint8_t *data, size_t len) {
    sce_forge_cursor_t c;
    c.data = data;
    c.len = len;
    c.pos = 0;
    c.admission = NULL;
    return c;
}

/* A cursor over the `len` bytes at `data`, a part of the frame `parent`
 * reads, judged by the admission `parent`'s read is (docs/adr/0229). */
static inline sce_forge_cursor_t sce_forge_cursor_part(const sce_forge_cursor_t *parent, const uint8_t *data,
                                                       size_t len) {
    sce_forge_cursor_t c = sce_forge_cursor_init(data, len);
    c.admission = parent->admission;
    return c;
}

static inline size_t sce_forge_cursor_remaining(const sce_forge_cursor_t *c) {
    return c->len - c->pos;
}

/* Peek the next `n` bytes without advancing. Returns NULL when the
 * cursor's tail is shorter than `n`. */
static inline const uint8_t *sce_forge_cursor_peek(const sce_forge_cursor_t *c, size_t n) {
    if (sce_forge_cursor_remaining(c) < n) {
        return NULL;
    }
    return c->data + c->pos;
}

/* Advance the cursor by `n` bytes. Returns false if `n` would
 * overrun the buffer. */
static inline bool sce_forge_cursor_advance(sce_forge_cursor_t *c, size_t n) {
    if (sce_forge_cursor_remaining(c) < n) {
        return false;
    }
    c->pos += n;
    return true;
}

/* The bytes of a ZInt that carry a continuation flag: a chain of this
 * many flagged bytes ends with a ninth that holds a full 8 data bits,
 * so no ZInt is longer than nine bytes, whatever the width of the field
 * that reads it (Appendix B of the protocol-synthesis RFC). */
#define SCE_FORGE_ZINT_FLAGGED_BYTES 8u

/* Read one ZInt, the canonical Zenoh variable-length integer, into *out
 * as `zenoh` and `zenoh-pico` read every one of them: an unsigned 64-bit
 * value, LSB-first, in at most nine bytes. Each of the first eight
 * carries 7 data bits in its low 7 and a continuation flag in bit 7; a
 * ninth carries a full 8 data bits and has no flag, so bit 63 rides in
 * its high bit and no chain is longer. Returns
 * SCE_FORGE_CODEC_NEED_MORE_BYTES when the buffer ends inside the chain. */
static inline sce_forge_codec_status_t sce_forge_cursor_read_zint(sce_forge_cursor_t *c, uint64_t *out) {
    uint64_t value = 0u;
    for (uint32_t group = 0u; group < SCE_FORGE_ZINT_FLAGGED_BYTES; ++group) {
        const uint8_t *p = sce_forge_cursor_peek(c, 1);
        if (p == NULL) {
            return SCE_FORGE_CODEC_NEED_MORE_BYTES;
        }
        (void)sce_forge_cursor_advance(c, 1);
        value |= (uint64_t)(*p & 0x7Fu) << (7u * group);
        if ((*p & 0x80u) == 0u) {
            *out = value;
            return SCE_FORGE_CODEC_OK;
        }
    }
    const uint8_t *last = sce_forge_cursor_peek(c, 1);
    if (last == NULL) {
        return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    (void)sce_forge_cursor_advance(c, 1);
    *out = value | ((uint64_t)(*last) << (7u * SCE_FORGE_ZINT_FLAGGED_BYTES));
    return SCE_FORGE_CODEC_OK;
}

/* Read a `vle_u<N>` field of `max_bits` width into *out: one ZInt
 * (sce_forge_cursor_read_zint, RFC §synth-5-B Appendix B), whatever the
 * width, and then the value held to the width. The wire of every width
 * is the same ZInt64, and the type bounds the value and not the
 * encoding: a narrow field accepts every encoding of a value it holds,
 * the padded ones included, as upstream Zenoh does, and refuses a value
 * past 2^max_bits - 1 with SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW, never a
 * longer encoding.
 *
 * Returns SCE_FORGE_CODEC_OK on success, SCE_FORGE_CODEC_NEED_MORE_BYTES
 * on truncation, SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW for a value past the
 * width. */
static inline sce_forge_codec_status_t sce_forge_cursor_read_vle_inner(sce_forge_cursor_t *c, uint32_t max_bits,
                                                                       uint64_t *out) {
    uint64_t value = 0u;
    sce_forge_codec_status_t st = sce_forge_cursor_read_zint(c, &value);
    if (st != SCE_FORGE_CODEC_OK) {
        return st;
    }
    if (max_bits < 64u && (value >> max_bits) != 0u) {
        return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW;
    }
    *out = value;
    return SCE_FORGE_CODEC_OK;
}

static inline sce_forge_codec_status_t sce_forge_cursor_read_vle_u16(sce_forge_cursor_t *c, uint16_t *out) {
    uint64_t v;
    sce_forge_codec_status_t st = sce_forge_cursor_read_vle_inner(c, 16, &v);
    if (st == SCE_FORGE_CODEC_OK) {
        *out = (uint16_t)v;
    }
    return st;
}

static inline sce_forge_codec_status_t sce_forge_cursor_read_vle_u32(sce_forge_cursor_t *c, uint32_t *out) {
    uint64_t v;
    sce_forge_codec_status_t st = sce_forge_cursor_read_vle_inner(c, 32, &v);
    if (st == SCE_FORGE_CODEC_OK) {
        *out = (uint32_t)v;
    }
    return st;
}

static inline sce_forge_codec_status_t sce_forge_cursor_read_vle_u64(sce_forge_cursor_t *c, uint64_t *out) {
    return sce_forge_cursor_read_vle_inner(c, 64, out);
}

/* The largest value a QUIC variable-length integer holds, 2^62 - 1
 * (RFC 9000 section 16, docs/adr/0198). */
#define SCE_FORGE_QUIC_VARINT_MAX UINT64_C(0x3FFFFFFFFFFFFFFF)

/* Read a `quic_varint_u<N>` field of `max_bits` width into *out: the
 * two highest bits of the first byte name a length of 1, 2, 4 or 8
 * bytes, and the remaining bits of those bytes hold the value, most
 * significant first (RFC 9000 section 16, docs/adr/0198). Every length
 * is read, a longer one than the value needs included, and the value is
 * held to the width.
 *
 * Returns SCE_FORGE_CODEC_OK on success, the cursor past the integer;
 * SCE_FORGE_CODEC_NEED_MORE_BYTES when the input ends inside it, the
 * cursor where it was; SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW for a value
 * past 2^max_bits - 1, the cursor past the integer. */
static inline sce_forge_codec_status_t sce_forge_cursor_read_quic_varint_inner(sce_forge_cursor_t *c, uint32_t max_bits,
                                                                               uint64_t *out) {
    const uint8_t *first = sce_forge_cursor_peek(c, 1);
    if (first == NULL) {
        return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    size_t len = (size_t)1u << (*first >> 6);
    const uint8_t *bytes = sce_forge_cursor_peek(c, len);
    if (bytes == NULL) {
        return SCE_FORGE_CODEC_NEED_MORE_BYTES;
    }
    uint64_t value = (uint64_t)(bytes[0] & 0x3Fu);
    for (size_t i = 1u; i < len; ++i) {
        value = (value << 8) | (uint64_t)bytes[i];
    }
    (void)sce_forge_cursor_advance(c, len);
    if (max_bits < 64u && (value >> max_bits) != 0u) {
        return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW;
    }
    *out = value;
    return SCE_FORGE_CODEC_OK;
}

static inline sce_forge_codec_status_t sce_forge_cursor_read_quic_varint_u8(sce_forge_cursor_t *c, uint8_t *out) {
    uint64_t v;
    sce_forge_codec_status_t st = sce_forge_cursor_read_quic_varint_inner(c, 8, &v);
    if (st == SCE_FORGE_CODEC_OK) {
        *out = (uint8_t)v;
    }
    return st;
}

static inline sce_forge_codec_status_t sce_forge_cursor_read_quic_varint_u16(sce_forge_cursor_t *c, uint16_t *out) {
    uint64_t v;
    sce_forge_codec_status_t st = sce_forge_cursor_read_quic_varint_inner(c, 16, &v);
    if (st == SCE_FORGE_CODEC_OK) {
        *out = (uint16_t)v;
    }
    return st;
}

static inline sce_forge_codec_status_t sce_forge_cursor_read_quic_varint_u32(sce_forge_cursor_t *c, uint32_t *out) {
    uint64_t v;
    sce_forge_codec_status_t st = sce_forge_cursor_read_quic_varint_inner(c, 32, &v);
    if (st == SCE_FORGE_CODEC_OK) {
        *out = (uint32_t)v;
    }
    return st;
}

static inline sce_forge_codec_status_t sce_forge_cursor_read_quic_varint_u64(sce_forge_cursor_t *c, uint64_t *out) {
    return sce_forge_cursor_read_quic_varint_inner(c, 64, out);
}

/* ── Write-side writer ──────────────────────────────────────────── */

/* Write-side cursor for codec emit. Wraps a caller-owned `uint8_t*`
 * buffer + capacity; bounded — raises SCE_FORGE_CODEC_BUFFER_OVERFLOW
 * when a write would exceed `cap`. Mirrors the read-side
 * `sce_forge_cursor_t` borrow contract: the caller owns the
 * destination storage, the writer holds a non-owning pointer.
 *
 * Fields are exposed by name (not opaque) so generated encode bodies
 * can fast-path through `bytes[pos++] = X` in the inlined helpers
 * below without an accessor call per byte. */
typedef struct {
    uint8_t *bytes;
    size_t cap;
    size_t pos;
} sce_forge_writer_t;

/* Wrap `buf` with write position 0. Caller owns the storage; the
 * writer does not free or extend it. */
static inline sce_forge_writer_t sce_forge_writer_init_buf(uint8_t *buf, size_t cap) {
    sce_forge_writer_t w;
    w.bytes = buf;
    w.cap = cap;
    w.pos = 0;
    return w;
}

/* A writer that stores nothing and counts what is written to it: its position
 * is the length of the bytes an encode writes, which a generated encode reads
 * as the encoded length of a body before it writes the body itself
 * (docs/adr/0058 §3). It has no buffer and never runs out of room, so an encode
 * over it fails only where the encode refuses its value. */
static inline sce_forge_writer_t sce_forge_writer_init_counting(void) {
    sce_forge_writer_t w;
    w.bytes = NULL;
    w.cap = SIZE_MAX;
    w.pos = 0;
    return w;
}

/* Bytes written by this writer instance since `init_buf`. Mirrors the
 * cpp `SceSink::position()` semantics — defined as the write offset,
 * not `cap - remaining`, so its meaning does not depend on the
 * backing buffer's capacity. Used by codec emit for offset-aware
 * writes (DMA-aligned field padding, length-prefix back-patching). */
static inline size_t sce_forge_writer_position(const sce_forge_writer_t *w) {
    return w->pos;
}

/* Remaining capacity from current position to end of buffer. */
static inline size_t sce_forge_writer_remaining(const sce_forge_writer_t *w) {
    return w->cap - w->pos;
}

/* Append `n` bytes from `data` to the underlying storage. Raises
 * SCE_FORGE_CODEC_BUFFER_OVERFLOW when the destination has
 * insufficient remaining capacity. Zero-length writes succeed even at
 * exact saturation (codec emit sites pass zero counts for absent
 * optional fields). */
static inline sce_forge_codec_status_t sce_forge_writer_write_bytes(sce_forge_writer_t *w, const uint8_t *data,
                                                                    size_t n) {
    if (n == 0) {
        return SCE_FORGE_CODEC_OK;
    }
    if (w->cap - w->pos < n) {
        return SCE_FORGE_CODEC_BUFFER_OVERFLOW;
    }
    /* A counting writer stores nothing (`sce_forge_writer_init_counting`). */
    if (w->bytes != NULL) {
        for (size_t i = 0; i < n; ++i) {
            w->bytes[w->pos + i] = data[i];
        }
    }
    w->pos += n;
    return SCE_FORGE_CODEC_OK;
}

/* Append a single byte. Inlined to keep the codec emit hot path one
 * branch per write. */
static inline sce_forge_codec_status_t sce_forge_writer_write_u8(sce_forge_writer_t *w, uint8_t v) {
    if (w->pos >= w->cap) {
        return SCE_FORGE_CODEC_BUFFER_OVERFLOW;
    }
    /* A counting writer stores nothing (`sce_forge_writer_init_counting`). */
    if (w->bytes != NULL) {
        w->bytes[w->pos] = v;
    }
    w->pos++;
    return SCE_FORGE_CODEC_OK;
}

/* Append `value` as a base-128 VLE of `max_bits` payload width. The
 * write-side counterpart of sce_forge_cursor_read_vle_inner: leading
 * bytes carry 7 data bits + a continuation flag; the final byte (after
 * at most VLE_LEN-1 continuation bytes) carries a full 8 data bits with
 * no flag, so a u64 caps at 9 bytes — canonical Zenoh ZInt (RFC
 * §synth-5-B Appendix B). VLE_LEN = ceil((max_bits-1)/7). */
static inline sce_forge_codec_status_t sce_forge_writer_write_vle_inner(sce_forge_writer_t *w, uint64_t value,
                                                                        uint32_t max_bits) {
    uint32_t cont_max = (max_bits - 1u + 6u) / 7u - 1u;
    uint64_t v = value;
    uint32_t n = 0u;
    while (v >= 0x80u && n < cont_max) {
        sce_forge_codec_status_t st = sce_forge_writer_write_u8(w, (uint8_t)((v & 0x7Fu) | 0x80u));
        if (st != SCE_FORGE_CODEC_OK) {
            return st;
        }
        v >>= 7;
        n++;
    }
    return sce_forge_writer_write_u8(w, (uint8_t)v);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_vle_u16(sce_forge_writer_t *w, uint16_t v) {
    return sce_forge_writer_write_vle_inner(w, (uint64_t)v, 16u);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_vle_u32(sce_forge_writer_t *w, uint32_t v) {
    return sce_forge_writer_write_vle_inner(w, (uint64_t)v, 32u);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_vle_u64(sce_forge_writer_t *w, uint64_t v) {
    return sce_forge_writer_write_vle_inner(w, v, 64u);
}

/* Append `value` as a QUIC variable-length integer of the shortest
 * length that holds it: one byte below 2^6, two below 2^14, four below
 * 2^30, eight from there (RFC 9000 section 16, docs/adr/0198). The
 * write-side counterpart of sce_forge_cursor_read_quic_varint_inner.
 * A value past 2^62 - 1 has no encoding and is refused with
 * SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW, writing nothing; the integer is
 * written whole or not at all. */
static inline sce_forge_codec_status_t sce_forge_writer_write_quic_varint_inner(sce_forge_writer_t *w, uint64_t value) {
    if (value > SCE_FORGE_QUIC_VARINT_MAX) {
        return SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW;
    }
    uint8_t buf[8];
    size_t len;
    uint8_t prefix;
    if (value < (UINT64_C(1) << 6)) {
        len = 1u;
        prefix = 0x00u;
    } else if (value < (UINT64_C(1) << 14)) {
        len = 2u;
        prefix = 0x40u;
    } else if (value < (UINT64_C(1) << 30)) {
        len = 4u;
        prefix = 0x80u;
    } else {
        len = 8u;
        prefix = 0xC0u;
    }
    for (size_t i = 0u; i < len; ++i) {
        buf[i] = (uint8_t)(value >> (8u * (len - 1u - i)));
    }
    buf[0] |= prefix;
    return sce_forge_writer_write_bytes(w, buf, len);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_quic_varint_u8(sce_forge_writer_t *w, uint8_t v) {
    return sce_forge_writer_write_quic_varint_inner(w, (uint64_t)v);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_quic_varint_u16(sce_forge_writer_t *w, uint16_t v) {
    return sce_forge_writer_write_quic_varint_inner(w, (uint64_t)v);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_quic_varint_u32(sce_forge_writer_t *w, uint32_t v) {
    return sce_forge_writer_write_quic_varint_inner(w, (uint64_t)v);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_quic_varint_u64(sce_forge_writer_t *w, uint64_t v) {
    return sce_forge_writer_write_quic_varint_inner(w, v);
}

/* Multi-byte helpers — explicit endianness, no host-byte-order
 * dependence. Forwards to `write_bytes` so the bounded check fires
 * once per call. */
static inline sce_forge_codec_status_t sce_forge_writer_write_u16_le(sce_forge_writer_t *w, uint16_t v) {
    uint8_t buf[2] = {(uint8_t)v, (uint8_t)(v >> 8)};
    return sce_forge_writer_write_bytes(w, buf, 2);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_u16_be(sce_forge_writer_t *w, uint16_t v) {
    uint8_t buf[2] = {(uint8_t)(v >> 8), (uint8_t)v};
    return sce_forge_writer_write_bytes(w, buf, 2);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_u32_le(sce_forge_writer_t *w, uint32_t v) {
    uint8_t buf[4] = {(uint8_t)v, (uint8_t)(v >> 8), (uint8_t)(v >> 16), (uint8_t)(v >> 24)};
    return sce_forge_writer_write_bytes(w, buf, 4);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_u32_be(sce_forge_writer_t *w, uint32_t v) {
    uint8_t buf[4] = {(uint8_t)(v >> 24), (uint8_t)(v >> 16), (uint8_t)(v >> 8), (uint8_t)v};
    return sce_forge_writer_write_bytes(w, buf, 4);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_u64_le(sce_forge_writer_t *w, uint64_t v) {
    uint8_t buf[8] = {(uint8_t)v,         (uint8_t)(v >> 8),  (uint8_t)(v >> 16), (uint8_t)(v >> 24),
                      (uint8_t)(v >> 32), (uint8_t)(v >> 40), (uint8_t)(v >> 48), (uint8_t)(v >> 56)};
    return sce_forge_writer_write_bytes(w, buf, 8);
}

static inline sce_forge_codec_status_t sce_forge_writer_write_u64_be(sce_forge_writer_t *w, uint64_t v) {
    uint8_t buf[8] = {(uint8_t)(v >> 56), (uint8_t)(v >> 48), (uint8_t)(v >> 40), (uint8_t)(v >> 32),
                      (uint8_t)(v >> 24), (uint8_t)(v >> 16), (uint8_t)(v >> 8),  (uint8_t)v};
    return sce_forge_writer_write_bytes(w, buf, 8);
}

/* True when `len` is at most `bound`. A generated codec asks it of every host
 * length it holds to a bound: a length its struct holds beside an array of
 * `bound` members, before the first byte is written, and the bytes a decode has
 * left, before it cuts them (docs/adr/0077 §2). A function rather than a
 * comparison written at the call site: a `size_t` is as wide as the target
 * makes it (C11 7.20.3 guarantees only 65535), and a comparison the type already
 * decides is a warning under -Wtype-limits. The bound is a `uint64_t` so one
 * past `SIZE_MAX` keeps its value rather than wrapping. A signed length that is
 * negative is a huge `size_t` here, so it is above. */
static inline bool sce_forge_length_within_bound(size_t len, uint64_t bound) {
    return (uint64_t)len <= bound;
}

/* True when none of the `len` bytes at `data` is other than zero, which holds
 * of no bytes too: a byte string the document states holds a byte that is not
 * zero (`sce:nonzero`, docs/adr/0100 §6) is refused where this holds, as
 * SCE_FORGE_CODEC_BYTES_ALL_ZERO, by a decode of the bytes it read and by an
 * encode of the bytes its source presents. */
static inline bool sce_forge_all_zero(const uint8_t *data, size_t len) {
    for (size_t i = 0; i < len; ++i) {
        if (data[i] != 0u) {
            return false;
        }
    }
    return true;
}

/* How a source presents the entries of a list or a chain to a generated encode
 * (docs/adr/0081 §2): a begin and next pair over the context the list is
 * presented with. Each answers an entry as a pointer the entry codec's source
 * table is handed as its context, or NULL past the last entry, so an array, a
 * linked list or any store of the consumer's own is walked where it is held,
 * with no copy. A walk presents the same entries each time it is run from its
 * beginning for as long as the list is presented: the list's maker walks it to
 * count the entries, and an encode walks it again to write them. One walk is a
 * table in read-only memory for each type of list. */
typedef struct {
    /* The first entry of the list at `ctx`, or NULL where it holds none. */
    const void *(*begin)(const void *ctx);
    /* The entry after `entry` of the list at `ctx`, or NULL where `entry` is
     * its last. */
    const void *(*next)(const void *ctx, const void *entry);
} sce_forge_walk_t;

/* Generated codec emit helper: propagate writer status or continue.
 * Each write call in a generated encode body returns
 * `sce_forge_codec_status_t`; this macro folds the "if non-OK, return"
 * pattern that would otherwise need a 4-line block per write. Lives in
 * the runtime header (not generated per-codec) so its semantics are
 * reviewable in one place. Local `_sce_fw_st` is name-mangled to keep
 * it from clashing with caller-scoped locals. */
#define SCE_FORGE_TRY_WRITE(expr)                                                                                      \
    do {                                                                                                               \
        sce_forge_codec_status_t _sce_fw_st = (expr);                                                                  \
        if (_sce_fw_st != SCE_FORGE_CODEC_OK)                                                                          \
            return _sce_fw_st;                                                                                         \
    } while (0)

/* Whether `[p, p + n)` is a well-formed UTF-8 byte sequence (RFC 3629): true
 * for the empty range, false on any malformed sequence. The test is the C
 * runtime's `sce_text_is_utf8` (sce/text.h), the one test of UTF-8 the C lane
 * has, so a codec's text and every other text are held to the same octets.
 *
 * Used by codec decode bodies emitted from `sce:type="string"` fields —
 * malformed input surfaces as SCE_FORGE_CODEC_INVALID_UTF8. */
static inline bool sce_forge_is_valid_utf8(const uint8_t *p, size_t n) {
    return sce_text_is_utf8((const char *)p, n);
}

/* ---- Admission of a chain's entries (docs/adr/0229) ----------------------
 *
 * A chain that states which entries it admits (docs/adr/0173 decision 5,
 * docs/adr/0199) is judged by a participant's read, entry by entry as the
 * read reaches it, by the admission set the read names; an observer's read
 * judges nothing. The read is a participant's where its cursor holds an
 * admission (`sce_forge_cursor_t::admission`), which a codec's
 * `<codec>_decode_admitting` sets for the one read. Each chain's rules are a
 * constant of its codec (`sce_forge_chain_rules_t`), each set a constant of
 * the codec whose document names it (`sce_forge_admission_set_t`), and one
 * function judges every entry (`sce_forge_chain_admit`), as the Rust
 * runtime's `ChainAdmit::admit` does. */

/* The most identities a chain knows: one bit of a read's `seen` each. */
#define SCE_FORGE_KNOWN_IDENTITIES 64u

/* Why an entry is refused (docs/adr/0199, D5), in the order they are judged
 * after the reserved value. */
typedef enum {
    /* An identity the chain does not know, marked mandatory, where the set
     * refuses such an entry. */
    SCE_FORGE_REFUSAL_UNKNOWN_MANDATORY = 1,
    /* The value the chain reserves of its carrier, where the set refuses it,
     * or leaves it to the chain and the chain does (D2). */
    SCE_FORGE_REFUSAL_RESERVED = 2,
    /* A second entry of a known identity whose repeat the chain refuses. */
    SCE_FORGE_REFUSAL_REPEATED = 3,
    /* A known identity's body its codec refuses (D4); the codec's status is
     * the refused entry's `body_status`. */
    SCE_FORGE_REFUSAL_MALFORMED_BODY = 4,
    /* The bytes a known identity's body leaves unread, where the set refuses
     * them. */
    SCE_FORGE_REFUSAL_UNREAD_BODY = 5,
} sce_forge_refusal_t;

/* What a set says of an entry whose carrier holds the value its chain reserves
 * (docs/adr/0199, D2). */
typedef enum {
    /* The entry is judged as if its chain reserved nothing. */
    SCE_FORGE_RESERVED_READ = 0,
    /* The entry refuses the frame. */
    SCE_FORGE_RESERVED_REFUSE = 1,
    /* The entry does what the chain's own document says of it: it refuses the
     * frame where the chain states `reserved="refuse"`, and is judged as if
     * nothing were reserved where it does not. The rule of the set of the
     * document's own rules, and of no set a document names. */
    SCE_FORGE_RESERVED_AS_STATED = 2,
} sce_forge_reserved_rule_t;

/* The read of a known identity's body from a cursor over the bytes of its
 * entry after the identifier carrier (D4): the status the body's codec
 * answers, the cursor left where the codec stopped. */
typedef sce_forge_codec_status_t (*sce_forge_body_read_t)(sce_forge_cursor_t *cursor);

/* The chain an entry belongs to: the number of the chain among the chains of
 * its document set (docs/adr/0225, D7, sixteenth amendment), which a caller
 * compares, or matches in a `switch`, with the constant the chain's codec names
 * it by, `<CODEC>_<FIELD>_SITE`. It is a number of its set and of nothing else:
 * the generator refuses a set two of whose chains are one. It holds no
 * address, and the names it stands for are the codec's
 * `<codec>_chain_site_name`'s to say. */
typedef uint32_t sce_forge_chain_site_t;

/* The names a chain's site stands for: the document name of the codec that
 * declares the chain, and the id of the chain's field. */
typedef struct {
    const char *codec;
    const char *field;
} sce_forge_chain_site_name_t;

/* One identity a chain knows, whole, its mark among its bits (docs/adr/0199,
 * amendment of 2026-12-10): whether a second entry of it refuses the frame,
 * and the read of its body where a codec of the document reads it. */
typedef struct {
    uint64_t id;
    bool refuse_repeat;
    sce_forge_body_read_t body;
} sce_forge_known_t;

/* The rules of one chain: the identities it knows, ascending, in a table that
 * ends with an entry whose `id` is `UINT64_MAX` past its `known_len`, so a
 * table whose every identity a build leaves out (D3) is no empty array; the
 * range of the carrier an identity is read off, the bit that marks an entry
 * mandatory, the reserved value where the chain reserves one (`reserved_mask`
 * zero where it does not) and whether the chain's own document refuses it
 * (`refuse_reserved`), and the byte a body starts at. The shift and that rule
 * stand beside the site, which leaves no gap before an address. */
typedef struct {
    sce_forge_chain_site_t site;
    uint8_t id_shift;
    bool refuse_reserved;
    const sce_forge_known_t *known;
    size_t known_len;
    uint64_t id_mask;
    uint64_t mandatory_mask;
    uint64_t reserved_mask;
    uint64_t reserved_bits;
    size_t body_at;
} sce_forge_chain_rules_t;

/* A known identity whose body an admission set reads by a codec of its own
 * (docs/adr/0199, amendment of 2026-12-10). */
typedef struct {
    sce_forge_chain_site_t site;
    uint64_t id;
    const char *codec;
    sce_forge_body_read_t read;
} sce_forge_set_body_t;

/* A set of rules a read judges the chains it reads by (D1). `reserved` is a
 * `sce_forge_reserved_rule_t`, held in a byte beside the two others. */
typedef struct {
    bool refuse_unknown_mandatory;
    uint8_t reserved;
    bool refuse_unread_body;
    const sce_forge_set_body_t *bodies;
    size_t bodies_len;
} sce_forge_admission_set_t;

/* The rules every document states where it names no set: an unknown
 * mandatory entry refused, the reserved value as each chain states it, a
 * body's unread bytes read past. */
static inline const sce_forge_admission_set_t *sce_forge_admission_document(void) {
    static const sce_forge_admission_set_t document = {true, SCE_FORGE_RESERVED_AS_STATED, false, NULL, 0u};
    return &document;
}

/* The entry an admission refused: its chain, its place among the chain's
 * entries, counted from zero, its identity, whole, whether it was marked
 * mandatory, why, and the status its body's codec answered where that is
 * why. */
typedef struct {
    sce_forge_chain_site_t site;
    size_t entry;
    uint64_t identity;
    bool mandatory;
    sce_forge_refusal_t why;
    sce_forge_codec_status_t body_status;
} sce_forge_refused_entry_t;

/* A participant's read: the set it judges by, and the entry it refused once it
 * refused one. */
typedef struct sce_forge_admission {
    const sce_forge_admission_set_t *set;
    bool refused_any;
    sce_forge_refused_entry_t refused;
} sce_forge_admission_t;

/* The admission of a read judged by `set`, the document's rules where NULL. */
static inline sce_forge_admission_t sce_forge_admission_init(const sce_forge_admission_set_t *set) {
    sce_forge_admission_t a;
    a.set = set != NULL ? set : sce_forge_admission_document();
    a.refused_any = false;
    a.refused.site = 0u;
    a.refused.entry = 0u;
    a.refused.identity = 0u;
    a.refused.mandatory = false;
    a.refused.why = SCE_FORGE_REFUSAL_UNKNOWN_MANDATORY;
    a.refused.body_status = SCE_FORGE_CODEC_OK;
    return a;
}

/* The identity, whole, of the entry whose identifier carrier is `carrier`. */
static inline uint64_t sce_forge_chain_identity(const sce_forge_chain_rules_t *rules, uint64_t carrier) {
    return (rules->id_shift >= 64u ? 0u : (carrier >> rules->id_shift)) & rules->id_mask;
}

/* Whether this build of the chain knows the identity `id` (D3). */
static inline bool sce_forge_chain_knows(const sce_forge_chain_rules_t *rules, uint64_t id) {
    for (size_t k = 0u; k < rules->known_len; ++k) {
        if (rules->known[k].id == id) {
            return true;
        }
    }
    return false;
}

/* Whether `set` refuses the entry whose identifier carrier is `carrier` for the
 * value the chain `rules` states reserves (docs/adr/0199, D2). */
static inline bool sce_forge_chain_refuses_reserved(const sce_forge_admission_set_t *set,
                                                    const sce_forge_chain_rules_t *rules, uint64_t carrier) {
    bool refuses = false;
    switch ((sce_forge_reserved_rule_t)set->reserved) {
    case SCE_FORGE_RESERVED_READ:
        break;
    case SCE_FORGE_RESERVED_REFUSE:
        refuses = true;
        break;
    case SCE_FORGE_RESERVED_AS_STATED:
        refuses = rules->refuse_reserved;
        break;
    }
    return refuses && rules->reserved_mask != 0u && (carrier & rules->reserved_mask) == rules->reserved_bits;
}

/* Judge the entry of the chain `rules` states whose identifier carrier is
 * `carrier`, which occupies the `len` bytes at `entry` and is the chain's
 * entry `place`, counted from zero, by the set of `admission`, `*seen`
 * holding the known identities the chain has read before it, which this
 * notes. The order is fixed (docs/adr/0199, D5): the
 * reserved value, where the set refuses it or leaves it to the chain and the
 * chain does (`sce_forge_chain_refuses_reserved`), whatever the entry's mark; then
 * the identity, whole, a known one by its repeat and then its body, read by
 * the codec the set names for it, else the document's, an unknown one by its
 * mark where the set refuses such an entry. A body's codec that refuses for
 * the capacity a deployment gives its value (docs/adr/0077 §7) refuses no
 * entry: the body is well formed, and the node holds less than it. Answers
 * SCE_FORGE_CODEC_OK, or SCE_FORGE_CODEC_CHAIN_ENTRY_REFUSED with the entry
 * recorded in `admission->refused`. */
static inline sce_forge_codec_status_t sce_forge_chain_admit(sce_forge_admission_t *admission,
                                                             const sce_forge_chain_rules_t *rules, uint64_t carrier,
                                                             const uint8_t *entry, size_t len, size_t place,
                                                             uint64_t *seen) {
    const sce_forge_admission_set_t *set = admission->set;
    const uint64_t id = sce_forge_chain_identity(rules, carrier);
    sce_forge_refusal_t why = SCE_FORGE_REFUSAL_UNKNOWN_MANDATORY;
    sce_forge_codec_status_t body_status = SCE_FORGE_CODEC_OK;
    bool refused = false;
    size_t at = rules->known_len;
    for (size_t k = 0u; k < rules->known_len; ++k) {
        if (rules->known[k].id == id) {
            at = k;
            break;
        }
    }
    if (sce_forge_chain_refuses_reserved(set, rules, carrier)) {
        why = SCE_FORGE_REFUSAL_RESERVED;
        refused = true;
    } else if (at == rules->known_len) {
        if ((carrier & rules->mandatory_mask) != 0u && set->refuse_unknown_mandatory) {
            why = SCE_FORGE_REFUSAL_UNKNOWN_MANDATORY;
            refused = true;
        }
    } else {
        const uint64_t bit = (uint64_t)1u << at;
        const bool again = (*seen & bit) != 0u;
        *seen |= bit;
        if (again && rules->known[at].refuse_repeat) {
            why = SCE_FORGE_REFUSAL_REPEATED;
            refused = true;
        } else {
            sce_forge_body_read_t read = rules->known[at].body;
            for (size_t b = 0u; b < set->bodies_len; ++b) {
                if (set->bodies[b].id == id && set->bodies[b].site == rules->site) {
                    read = set->bodies[b].read;
                    break;
                }
            }
            if (read != NULL) {
                const size_t from = rules->body_at < len ? rules->body_at : len;
                sce_forge_cursor_t body = sce_forge_cursor_init(entry + from, len - from);
                const sce_forge_codec_status_t st = read(&body);
                if (st != SCE_FORGE_CODEC_OK && st != SCE_FORGE_CODEC_CAPACITY_EXCEEDED) {
                    why = SCE_FORGE_REFUSAL_MALFORMED_BODY;
                    body_status = st;
                    refused = true;
                } else if (set->refuse_unread_body && sce_forge_cursor_remaining(&body) != 0u) {
                    why = SCE_FORGE_REFUSAL_UNREAD_BODY;
                    refused = true;
                }
            }
        }
    }
    if (!refused) {
        return SCE_FORGE_CODEC_OK;
    }
    admission->refused_any = true;
    admission->refused.site = rules->site;
    admission->refused.entry = place;
    admission->refused.identity = id;
    admission->refused.mandatory = (carrier & rules->mandatory_mask) != 0u;
    admission->refused.why = why;
    admission->refused.body_status = body_status;
    return SCE_FORGE_CODEC_CHAIN_ENTRY_REFUSED;
}

/* Judge the entry of the chain `rules` states that the read of `cursor` has
 * just read, from the byte `from` of the cursor's frame to where it stands,
 * whose identifier carrier is `carrier` and which is the chain's entry `place`
 * (`sce_forge_chain_admit`), where the read is a participant's. An observer's
 * read, whose cursor holds no admission, judges nothing and answers
 * SCE_FORGE_CODEC_OK. Each chain that states which entries it admits calls it
 * after each entry its walk reads (docs/adr/0229). */
static inline sce_forge_codec_status_t sce_forge_cursor_admit(const sce_forge_cursor_t *cursor,
                                                              const sce_forge_chain_rules_t *rules, uint64_t carrier,
                                                              size_t from, size_t place, uint64_t *seen) {
    if (cursor->admission == NULL) {
        return SCE_FORGE_CODEC_OK;
    }
    return sce_forge_chain_admit(cursor->admission, rules, carrier, cursor->data + from, cursor->pos - from, place,
                                 seen);
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_C_FORGE_CODEC_H */
