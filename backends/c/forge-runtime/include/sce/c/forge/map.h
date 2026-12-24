/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * The value of a `map<K, V>[B]` and of a `set<K>[B]` (docs/adr/0108, D1 to D8) as a
 * C11 machine holds it: one algorithm for both, the set being the map whose entries
 * carry no value.
 *
 * A map holds at most `B` entries in the order their keys were first put (D2). Its
 * storage is the value itself, reserved whole where the machine holds it (D4,
 * "Storage"), and it is (D8):
 *
 *   - an array of `B` entry slots with a free list of the unused ones, so a put takes
 *     a free slot and a remove gives it back, and no operation moves an entry;
 *   - a doubly linked order through the slots, which is the order a walk, the saved
 *     form and a host's view follow: a put links its slot last, a replace leaves the
 *     links alone, and a remove unlinks its slot;
 *   - an open-addressing index of exactly twice the bound's cells, from the hash of a
 *     key to its slot, its first cell chosen by multiplying the hash into that range,
 *     probed linearly, with tombstones a put reuses and a rebuild clears once they
 *     outnumber the live entries.
 *
 * A slot is named by its position, one past its place in the array, so that 0 is no
 * slot and storage of zero bytes is a map with no entry.
 *
 * A map may instead keep its slots in runs its host lends for the map's life
 * (docs/adr/0154, D1): a run of slots and no index (`prefix##_init_over`), a lookup then
 * comparing the key with each key the map holds and hashing none, or a run of slots and a
 * run of index cells, twice as many as the slots it takes (`prefix##_init_over_indexed`).
 * Its limit is the slots it is lent, at most its bound, and its value holds no slot, so a
 * map lent no slot costs its core and no byte more. A lent map's slot keeps a generation,
 * and a host reads the slot each entry is held in as SCE's one generational index
 * (`sce_map_slot_t`, `sce/slot_index.h`, D2): an entry stays in its slot from the put
 * that inserts it to the remove that takes it out, a remove or a clear moves the slot's
 * generation on, so a slot kept past its entry names none, and a slot that would wrap its
 * generation is retired, never taken again. What a document sees of a lent map is what it
 * sees of a map that holds its own arrays given the same operations, but that a put into
 * a map holding its limit answers `full` there. A walk's copy of a lent map is kept in the
 * map of the same key, value and bound that holds its own arrays (D3).
 *
 * The hash is SipHash-1-3 under the 128-bit seed each map is started with
 * (`sce_map_seed_t`), over the canonical bytes of the key: two keys are one key
 * exactly when they write the same bytes. A fixed-width integer writes its value as
 * the 16 little-endian bytes of the 128-bit integer it is, whatever its own width, so
 * a narrower or a wider value finds the key of the same number; a `bool` one byte; a
 * value of an enum the number its constant carries, as an unsigned integer; a text
 * and a byte string their length as eight little-endian bytes and then their bytes;
 * a record its fields in the order its schema declares them. A key is looked up by a
 * pointer to a value of any type and the function that writes that value's canonical
 * bytes (`sce_map_feed_fn`), so a probe of another width, a text pointer and a
 * payload taken whole each find the key whose bytes they write. Nothing a document
 * or a host sees depends on the hash: the order is the links', and a map restored
 * under another seed is the same map.
 *
 * C has no generic type, so `SCE_MAP_DECLARE` and `SCE_SET_DECLARE` declare the type
 * of one key, value and bound, with the few functions that take its key and value by
 * type; every other operation is one function of this header over the map's address,
 * which the type describes to it through the layout it is started with
 * (`sce_map_layout_t`).
 *
 * A function that takes a key by type takes a key as narrow as a word, a number, a `bool`
 * or a value of an enum, as it is. The type of a key as wide as its bound, a text, a byte
 * string or a record, is declared by the macro of its shape that says `WIDE_KEY`
 * (`SCE_MAP_WIDE_KEY_DECLARE`, `SCE_MAP_NESTED_WIDE_KEY_DECLARE`,
 * `SCE_MAP_HOLDING_WIDE_KEY_DECLARE`, `SCE_SET_WIDE_KEY_DECLARE`), whose functions take a
 * pointer to the key, lent for the call (docs/adr/0175, D11), so that no copy of the key's
 * bound stands in the frame of the caller or of the function.
 *
 * A map may hold a map or a set as its value (docs/adr/0108, D12), declared with
 * `SCE_MAP_NESTED_DECLARE`: each such value is a started map, written where it stands
 * (`sce_map_value_mut`, `prefix##_put_entry`) and never copied through a frame, and the
 * value a read at an absent key gives is a started empty map too, so a read through it
 * finds nothing and never meets storage no map was started in. Each inner map hashes
 * under the seed drawn from the seed of the map that holds it (`sce_map_seed_of_inner`).
 * The functions a map of other values is put, started and assigned through are not those
 * of a map of maps, so a map of other values compiles none of it.
 *
 * A map's type may name the order it is walked in (docs/adr/0207, D1): a comparison of
 * two of its keys (`sce_map_before_fn`), which `SCE_MAP_ORDERED_DECLARE`,
 * `SCE_MAP_NESTED_ORDERED_DECLARE`, `SCE_MAP_HOLDING_ORDERED_DECLARE` and
 * `SCE_SET_ORDERED_DECLARE` take. Such a map holds its
 * entries and finds a key as every map does, so which entries it holds never depends on the
 * comparison, and it keeps the sorted positions of D5 where a map of the put order keeps
 * its links to the entry before: read by position, from the first slot on, the `prev` of
 * the slots is the slot of each entry in the order, and `next` stays the link to the entry
 * after, so a walk, a host's view and every storage are as they were and the map is of the
 * size of a map of the put order. A put of an absent key finds its place by a binary search
 * under the comparison and moves the positions after it up by one; a remove finds its
 * slot's position by a scan that compares slot numbers and moves the positions after it down
 * by one; nothing else calls the comparison (D4). The comparison is a strict total order
 * whose ties are the key's equality (D3), which the map relies on for the order of its walk
 * and for nothing else: one that is no order can misplace an entry in the walk, and can
 * neither lose an entry, nor hold a key twice, nor pass the bound.
 *
 * A machine without an entropy source takes the seed from its host. A host with no
 * entropy hands a fixed seed, and a map of such a machine can then be flooded by a
 * peer that knows the seed: a deployment that faces peers it does not trust hands a
 * seed drawn from entropy.
 *
 * Header-only, with no allocator: freestanding `<stdbool.h>`, `<stddef.h>`,
 * `<stdint.h>` and `<string.h>` only, and the runtime's byte view and failure record.
 */
#ifndef SCE_C_FORGE_MAP_H
#define SCE_C_FORGE_MAP_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/c/forge/algorithm.h"
#include "sce/c/forge/bytes.h"
#include "sce/portability.h"
#include "sce/slot_index.h"
#include "sce/text.h"

#ifdef __cplusplus
extern "C" {
#endif

/* ── the seed ──────────────────────────────────────────────────────────────────── */

/* The 128-bit key a map hashes its keys under (docs/adr/0108, D8): `k0` its low half and
 * `k1` its high half, as SipHash reads a key. */
typedef struct {
    uint64_t k0;
    uint64_t k1;
} sce_map_seed_t;

/* The seed of the two halves of a 128-bit key, low first. */
static inline sce_map_seed_t sce_map_seed_from_halves(uint64_t low, uint64_t high) {
    sce_map_seed_t seed;
    seed.k0 = low;
    seed.k1 = high;
    return seed;
}

/* The seed of the 16 bytes `bytes`: the first eight its low half and the last eight its
 * high half, each little-endian, as SipHash reads a key. */
static inline sce_map_seed_t sce_map_seed_of_bytes(const uint8_t bytes[16]) {
    uint64_t low = 0u;
    uint64_t high = 0u;
    for (unsigned i = 0u; i < 8u; ++i) {
        low |= (uint64_t)bytes[i] << (8u * i);
        high |= (uint64_t)bytes[i + 8u] << (8u * i);
    }
    return sce_map_seed_from_halves(low, high);
}

/* ── SipHash ───────────────────────────────────────────────────────────────────── */

/* SipHash with `compress_rounds` compression rounds and `final_rounds` finalization
 * rounds over a 128-bit key (Aumasson and Bernstein, "SipHash: a fast short-input PRF",
 * 2012). A map hashes with SipHash-1-3; the rounds are arguments so the one
 * implementation is held to the paper's SipHash-2-4 vectors. */
typedef struct {
    uint64_t v0;
    uint64_t v1;
    uint64_t v2;
    uint64_t v3;
    /* The bytes of the message not yet compressed, little-endian, at most 7. */
    uint64_t tail;
    /* How many bytes `tail` holds. */
    unsigned held;
    /* How many bytes were written in all; its low byte ends the message. */
    uint64_t length;
    unsigned compress_rounds;
    unsigned final_rounds;
} sce_siphash_t;

static inline uint64_t sce_siphash_rotate_(uint64_t value, unsigned by) {
    return (value << by) | (value >> (64u - by));
}

static inline void sce_siphash_round_(sce_siphash_t *s) {
    s->v0 += s->v1;
    s->v1 = sce_siphash_rotate_(s->v1, 13u);
    s->v1 ^= s->v0;
    s->v0 = sce_siphash_rotate_(s->v0, 32u);
    s->v2 += s->v3;
    s->v3 = sce_siphash_rotate_(s->v3, 16u);
    s->v3 ^= s->v2;
    s->v0 += s->v3;
    s->v3 = sce_siphash_rotate_(s->v3, 21u);
    s->v3 ^= s->v0;
    s->v2 += s->v1;
    s->v1 = sce_siphash_rotate_(s->v1, 17u);
    s->v1 ^= s->v2;
    s->v2 = sce_siphash_rotate_(s->v2, 32u);
}

static inline void sce_siphash_compress_(sce_siphash_t *s, uint64_t word) {
    s->v3 ^= word;
    for (unsigned i = 0u; i < s->compress_rounds; ++i) {
        sce_siphash_round_(s);
    }
    s->v0 ^= word;
}

/* A SipHash of the given rounds under `key`, with nothing written yet. */
static inline void sce_siphash_begin(sce_siphash_t *s, sce_map_seed_t key, unsigned compress_rounds,
                                     unsigned final_rounds) {
    s->v0 = key.k0 ^ UINT64_C(0x736f6d6570736575);
    s->v1 = key.k1 ^ UINT64_C(0x646f72616e646f6d);
    s->v2 = key.k0 ^ UINT64_C(0x6c7967656e657261);
    s->v3 = key.k1 ^ UINT64_C(0x7465646279746573);
    s->tail = 0u;
    s->held = 0u;
    s->length = 0u;
    s->compress_rounds = compress_rounds;
    s->final_rounds = final_rounds;
}

/* The next `len` bytes of the message: a message written in pieces hashes as the same
 * message written whole. */
static inline void sce_siphash_write(sce_siphash_t *s, const uint8_t *bytes, size_t len) {
    s->length += (uint64_t)len;
    for (size_t i = 0u; i < len; ++i) {
        s->tail |= (uint64_t)bytes[i] << (8u * s->held);
        s->held += 1u;
        if (s->held == 8u) {
            sce_siphash_compress_(s, s->tail);
            s->tail = 0u;
            s->held = 0u;
        }
    }
}

/* The hash of the message written, which ends it. */
static inline uint64_t sce_siphash_finish(sce_siphash_t *s) {
    sce_siphash_compress_(s, ((s->length & 0xffu) << 56) | s->tail);
    s->v2 ^= 0xffu;
    for (unsigned i = 0u; i < s->final_rounds; ++i) {
        sce_siphash_round_(s);
    }
    return s->v0 ^ s->v1 ^ s->v2 ^ s->v3;
}

/* The seed of the map numbered `ordinal` among those one machine holds: two SipHash-1-3
 * values of the number under `seed`, so each map of a machine is keyed apart from the
 * others and none of them by the seed itself. */
static inline sce_map_seed_t sce_map_seed_derive(sce_map_seed_t seed, uint32_t ordinal) {
    uint64_t halves[2];
    for (unsigned side = 0u; side < 2u; ++side) {
        sce_siphash_t sip;
        uint8_t message[5];
        message[0] = (uint8_t)side;
        for (unsigned i = 0u; i < 4u; ++i) {
            message[1u + i] = (uint8_t)(ordinal >> (8u * i));
        }
        sce_siphash_begin(&sip, seed, 1u, 3u);
        sce_siphash_write(&sip, message, sizeof(message));
        halves[side] = sce_siphash_finish(&sip);
    }
    return sce_map_seed_from_halves(halves[0], halves[1]);
}

/* The ordinal the seed of a map held as a value is drawn under, from the seed of the map
 * that holds it: past every ordinal a machine numbers its own maps with, so no inner map is
 * keyed as one of the machine's maps is. */
#define SCE_MAP_SEED_INNER_ORDINAL UINT32_MAX

/* The seed of each map the map seeded `outer` holds as a value (docs/adr/0108, D12 item 7):
 * one ordinal at every depth, each depth's seed drawn from the one above it, so the maps of
 * one depth are keyed apart from those of another and a restore draws them again from the
 * outer seed alone. */
static inline sce_map_seed_t sce_map_seed_of_inner(sce_map_seed_t outer) {
    return sce_map_seed_derive(outer, SCE_MAP_SEED_INNER_ORDINAL);
}

/* The seed a machine hands the child it starts under the invoke id `invoke_id`, from its own
 * `seed`: two SipHash-1-3 values of the id under `seed`, each message opened by a tag
 * (2 and 3) no seed of the machine's own maps opens its message with
 * (`sce_map_seed_derive`, 0 and 1), so the child's maps are keyed apart from the parent's,
 * and each child of one parent apart from the others. */
static inline sce_map_seed_t sce_map_seed_of_child(sce_map_seed_t seed, const char *invoke_id) {
    uint64_t halves[2];
    for (unsigned side = 0u; side < 2u; ++side) {
        sce_siphash_t sip;
        const uint8_t tag = (uint8_t)(2u + side);
        sce_siphash_begin(&sip, seed, 1u, 3u);
        sce_siphash_write(&sip, &tag, 1u);
        sce_siphash_write(&sip, (const uint8_t *)invoke_id, sce_text_length(invoke_id));
        halves[side] = sce_siphash_finish(&sip);
    }
    return sce_map_seed_from_halves(halves[0], halves[1]);
}

/* ── keys ──────────────────────────────────────────────────────────────────────── */

/* Where a key writes its canonical bytes: the hash, or a comparison with another key.
 * Each sink below begins with one of these, which its `write` is handed. */
typedef struct sce_map_sink sce_map_sink_t;

struct sce_map_sink {
    void (*write)(sce_map_sink_t *sink, const uint8_t *bytes, size_t len);
};

/* What writes the canonical bytes of the key at `key` into `sink`. */
typedef void (*sce_map_feed_fn)(const void *key, sce_map_sink_t *sink);

/* An unsigned integer of any width, as the 128-bit integer it is. */
static inline void sce_map_feed_uint(sce_map_sink_t *sink, uint64_t value) {
    uint8_t bytes[16];
    for (unsigned i = 0u; i < 8u; ++i) {
        bytes[i] = (uint8_t)(value >> (8u * i));
        bytes[8u + i] = 0u;
    }
    sink->write(sink, bytes, sizeof(bytes));
}

/* A signed integer of any width, as the 128-bit integer it is: its high half all ones
 * below zero. */
static inline void sce_map_feed_int(sce_map_sink_t *sink, int64_t value) {
    const uint64_t bits = (uint64_t)value;
    const uint8_t fill = (uint8_t)(value < 0 ? 0xffu : 0u);
    uint8_t bytes[16];
    for (unsigned i = 0u; i < 8u; ++i) {
        bytes[i] = (uint8_t)(bits >> (8u * i));
        bytes[8u + i] = fill;
    }
    sink->write(sink, bytes, sizeof(bytes));
}

static inline void sce_map_feed_bool(sce_map_sink_t *sink, bool value) {
    const uint8_t byte = (uint8_t)(value ? 1u : 0u);
    sink->write(sink, &byte, 1u);
}

/* A byte string: its length as eight little-endian bytes, then its bytes. */
static inline void sce_map_feed_bytes(sce_map_sink_t *sink, const uint8_t *data, size_t len) {
    uint8_t length[8];
    for (unsigned i = 0u; i < 8u; ++i) {
        length[i] = (uint8_t)((uint64_t)len >> (8u * i));
    }
    sink->write(sink, length, sizeof(length));
    if (len != 0u) {
        sink->write(sink, data, len);
    }
}

/* A text: the byte string of its UTF-8 bytes. */
static inline void sce_map_feed_text(sce_map_sink_t *sink, const char *text) {
    sce_map_feed_bytes(sink, (const uint8_t *)text, sce_text_length(text));
}

/* The feeds of the keys whose type this header knows: each integer type, `bool`, a
 * text held in a buffer whose text begins it (`sce_static_string_<N>_t`), and the
 * probes a read looks a key up by (`SCE_MAP_KEY_*`): a 64-bit integer of either sign,
 * a pointer to a text and a byte view. */
#define SCE_MAP_INTEGER_KEY_(name, held, feed, wide)                                                                   \
    static inline void sce_map_key_##name(const void *key, sce_map_sink_t *sink) {                                     \
        feed(sink, (wide)(*(const held *)key));                                                                        \
    }
SCE_MAP_INTEGER_KEY_(uint8, uint8_t, sce_map_feed_uint, uint64_t)
SCE_MAP_INTEGER_KEY_(uint16, uint16_t, sce_map_feed_uint, uint64_t)
SCE_MAP_INTEGER_KEY_(uint32, uint32_t, sce_map_feed_uint, uint64_t)
SCE_MAP_INTEGER_KEY_(uint64, uint64_t, sce_map_feed_uint, uint64_t)
SCE_MAP_INTEGER_KEY_(int8, int8_t, sce_map_feed_int, int64_t)
SCE_MAP_INTEGER_KEY_(int16, int16_t, sce_map_feed_int, int64_t)
SCE_MAP_INTEGER_KEY_(int32, int32_t, sce_map_feed_int, int64_t)
SCE_MAP_INTEGER_KEY_(int64, int64_t, sce_map_feed_int, int64_t)
#undef SCE_MAP_INTEGER_KEY_

static inline void sce_map_key_bool(const void *key, sce_map_sink_t *sink) {
    sce_map_feed_bool(sink, *(const bool *)key);
}

/* A text buffer, whose first member is the text it holds. */
static inline void sce_map_key_text(const void *key, sce_map_sink_t *sink) {
    sce_map_feed_text(sink, (const char *)key);
}

/* A pointer to a text. */
static inline void sce_map_key_text_at(const void *key, sce_map_sink_t *sink) {
    sce_map_feed_text(sink, *(const char *const *)key);
}

/* A byte view. */
static inline void sce_map_key_bytes_view(const void *key, sce_map_sink_t *sink) {
    const sce_forge_bytes_view_t *view = (const sce_forge_bytes_view_t *)key;
    sce_map_feed_bytes(sink, view->data, view->len);
}

/* The probe of a key, a value read where the probe is made and held for the expression
 * it stands in, which the feed of the same name reads: an integer as a 64-bit integer
 * of its sign (`sce_map_key_int64`, `sce_map_key_uint64`), a value of an enum as the
 * unsigned number its constant carries (`sce_map_key_uint64`), a `bool`
 * (`sce_map_key_bool`), a text (`sce_map_key_text_at`) and a byte string, a buffer or
 * a view (`sce_map_key_bytes_view`).
 *
 * In C each is the address of a compound literal. A generated algorithm is an inline
 * function of its header, which a C++ unit includes, and C++ has no compound literal and
 * takes the address of no temporary: there each is an object of the expression that
 * answers the address of the value it holds, and lasts as long as the expression does. */
#ifdef __cplusplus
#define SCE_MAP_PROBE_(name, type)                                                                                     \
    struct name {                                                                                                      \
        type held;                                                                                                     \
        const type *at() const {                                                                                       \
            return &held;                                                                                              \
        }                                                                                                              \
    };
SCE_MAP_PROBE_(sce_map_int_probe_t, int64_t)
SCE_MAP_PROBE_(sce_map_uint_probe_t, uint64_t)
SCE_MAP_PROBE_(sce_map_bool_probe_t, bool)
SCE_MAP_PROBE_(sce_map_bytes_probe_t, sce_forge_bytes_view_t)
#undef SCE_MAP_PROBE_

struct sce_map_text_probe_t {
    const char *held;

    const char *const *at() const {
        return &held;
    }
};

#define SCE_MAP_KEY_INT(value) (sce_map_int_probe_t{(int64_t)(value)}.at())
#define SCE_MAP_KEY_UINT(value) (sce_map_uint_probe_t{(uint64_t)(value)}.at())
#define SCE_MAP_KEY_BOOL(value) (sce_map_bool_probe_t{(value)}.at())
#define SCE_MAP_KEY_TEXT(value) (sce_map_text_probe_t{(value)}.at())
#define SCE_MAP_KEY_BYTES(value) (sce_map_bytes_probe_t{{(value).data, (value).len}}.at())
#else
#define SCE_MAP_KEY_INT(value) (&(const int64_t){(int64_t)(value)})
#define SCE_MAP_KEY_UINT(value) (&(const uint64_t){(uint64_t)(value)})
#define SCE_MAP_KEY_BOOL(value) (&(const bool){(value)})
#define SCE_MAP_KEY_TEXT(value) (&(const char *const){(value)})
#define SCE_MAP_KEY_BYTES(value) (&(const sce_forge_bytes_view_t){(value).data, (value).len})
#endif

/* How many bytes a key writes. */
typedef struct {
    sce_map_sink_t sink;
    size_t length;
} sce_map_count_sink_t;

static inline void sce_map_count_write_(sce_map_sink_t *sink, const uint8_t *bytes, size_t len) {
    (void)bytes;
    ((sce_map_count_sink_t *)sink)->length += len;
}

/* The bytes `expected` held against the bytes a key writes from position `start` on:
 * whether every one of them is equal, and how many were met. */
typedef struct {
    sce_map_sink_t sink;
    size_t start;
    const uint8_t *expected;
    size_t expected_len;
    size_t at;
    size_t met;
    bool equal;
} sce_map_window_t;

static inline void sce_map_window_write_(sce_map_sink_t *sink, const uint8_t *bytes, size_t len) {
    sce_map_window_t *window = (sce_map_window_t *)sink;
    const size_t begin = window->at;
    const size_t end = begin + len;
    const size_t low = begin > window->start ? begin : window->start;
    const size_t stop = window->start + window->expected_len;
    const size_t high = end < stop ? end : stop;
    window->at = end;
    if (low < high) {
        if (memcmp(bytes + (low - begin), window->expected + (low - window->start), high - low) != 0) {
            window->equal = false;
        }
        window->met += high - low;
    }
}

/* The bytes one key writes, each run held against the same run of the bytes `other`
 * writes, which is written again for each run: no key's bytes are held anywhere, so two
 * keys of any bound compare with nothing reserved for them. */
typedef struct {
    sce_map_sink_t sink;
    const void *other;
    sce_map_feed_fn other_feed;
    size_t at;
    bool equal;
} sce_map_matcher_t;

static inline void sce_map_matcher_write_(sce_map_sink_t *sink, const uint8_t *bytes, size_t len) {
    sce_map_matcher_t *matcher = (sce_map_matcher_t *)sink;
    if (matcher->equal && len != 0u) {
        sce_map_window_t window;
        window.sink.write = sce_map_window_write_;
        window.start = matcher->at;
        window.expected = bytes;
        window.expected_len = len;
        window.at = 0u;
        window.met = 0u;
        window.equal = true;
        matcher->other_feed(matcher->other, &window.sink);
        matcher->equal = window.equal && window.met == len;
    }
    matcher->at += len;
}

/* Whether the key `a`, written by `feed_a`, and the key `b`, written by `feed_b`, are
 * one key: they write the same bytes. */
static inline bool sce_map_same_key(const void *a, sce_map_feed_fn feed_a, const void *b, sce_map_feed_fn feed_b) {
    sce_map_count_sink_t length;
    sce_map_matcher_t matcher;
    length.sink.write = sce_map_count_write_;
    length.length = 0u;
    feed_b(b, &length.sink);
    matcher.sink.write = sce_map_matcher_write_;
    matcher.other = b;
    matcher.other_feed = feed_b;
    matcher.at = 0u;
    matcher.equal = true;
    feed_a(a, &matcher.sink);
    return matcher.equal && matcher.at == length.length;
}

typedef struct {
    sce_map_sink_t sink;
    sce_siphash_t sip;
} sce_map_hash_sink_t;

static inline void sce_map_hash_write_(sce_map_sink_t *sink, const uint8_t *bytes, size_t len) {
    sce_siphash_write(&((sce_map_hash_sink_t *)sink)->sip, bytes, len);
}

/* The SipHash-1-3 of the key `key`, written by `feed`, under `seed`. */
static inline uint64_t sce_map_hash(sce_map_seed_t seed, const void *key, sce_map_feed_fn feed) {
    sce_map_hash_sink_t hash;
    hash.sink.write = sce_map_hash_write_;
    sce_siphash_begin(&hash.sip, seed, 1u, 3u);
    feed(key, &hash.sink);
    return sce_siphash_finish(&hash.sip);
}

/* The cell of an index of `cells` cells a hash starts its probe at: the high 64 bits of
 * the product of the two, which spreads a hash over any number of cells. */
static inline size_t sce_map_home(uint64_t hash, uint32_t cells) {
    const uint64_t low = (hash & UINT64_C(0xffffffff)) * (uint64_t)cells;
    const uint64_t high = (hash >> 32) * (uint64_t)cells;
    return (size_t)((high + (low >> 32)) >> 32);
}

/* ── the map ───────────────────────────────────────────────────────────────────── */

/* No slot: the end of a list of slots, and the position before the first. */
#define SCE_MAP_NO_ENTRY 0u
/* An index cell no key ever took. */
#define SCE_MAP_CELL_EMPTY 0u
/* An index cell whose key was removed: a probe goes on past it, and a put may take it. */
#define SCE_MAP_CELL_TOMBSTONE UINT32_MAX

/* What a put did (docs/adr/0108, D4), which a statechart's `<sce:put outcome>` writes as
 * the variant of the same name of the standard `put_outcome` enum. */
typedef enum {
    /* The key was absent, and its entry is now the last in the map's order. */
    SCE_MAP_PUT_INSERTED = 0,
    /* The key was present, and its value is replaced where it stands. */
    SCE_MAP_PUT_REPLACED = 1,
    /* The key was absent and the map holds its bound: the map is as it was. */
    SCE_MAP_PUT_FULL = 2
} sce_map_put_outcome_t;

/* What a remove did, which `<sce:remove outcome>` writes as the variant of the same name
 * of the standard `remove_outcome` enum. */
typedef enum {
    /* The key was present, and its entry is gone; the others keep their order. */
    SCE_MAP_REMOVE_REMOVED = 0,
    /* The key was absent: the map is as it was. */
    SCE_MAP_REMOVE_ABSENT = 1
} sce_map_remove_outcome_t;

/* The first member of each slot: the hash of its key, which a rebuild of the index reads
 * instead of hashing again, and its neighbours, in the map's order for a slot in use and
 * on the free list (`next` alone) for one that is not. In a map whose type names its order
 * (docs/adr/0207, D5) `prev` is no link of the slot's own: the `prev` of the slot numbered
 * `p + 1` is the slot of the entry at the position `p` of the order, for each `p` below the
 * count of the entries, and no slot past them. */
typedef struct {
    uint64_t hash;
    uint32_t prev;
    uint32_t next;
    bool used;
} sce_map_links_t;

/* What keeps a map's slots (docs/adr/0154, D1): the map value itself, its slots and its
 * index in it (`prefix##_t`), or runs its host lends for the map's life
 * (`prefix##_lent_t`): a run of slots and no index, a lookup comparing the key with each
 * key the map holds and hashing none, or a run of slots and a run of index cells, twice as
 * many as the slots the map may take, probed as an owned map's index is. */
typedef enum { SCE_MAP_OWNED = 0, SCE_MAP_LENT = 1, SCE_MAP_LENT_INDEXED = 2 } sce_map_storage_t;

/* What one map type is, as `SCE_MAP_DECLARE` and `SCE_SET_DECLARE` describe it: its
 * bound, where a slot holds its key and its value and how large each is, where the map
 * holds its index, its slots and the value a read at an absent key gives, and the feed
 * of its key. A set's value is of size 0. For a map whose host lends its slots, what
 * keeps them, where its value holds the runs it was lent (`sce_map_runs_t`) and where
 * each slot keeps its generation (docs/adr/0154, D1 and D2), the index and slot offsets
 * then unused; both offsets 0 for a map that holds its own arrays. `owned` answers the
 * layout of the map of the same key, value and bound that holds its own arrays, what a
 * lent map is copied into for a walk (D3): the layout itself for such a map. `before` is
 * the comparison the map's type names its order by (docs/adr/0207, D1), NULL for a map
 * walked in the order its keys were first put. */
typedef struct sce_map_layout sce_map_layout_t;

/* Whether the key at `a` is walked before the key at `b` (docs/adr/0207, D2), each a key as
 * the map holds it, in a slot: the comparison a map's type names its order by, a strict
 * total order whose ties are the key's equality (D3). A put of an absent key calls it, once
 * for each halving of the entries held, and nothing else does (D4). */
typedef bool (*sce_map_before_fn)(const void *a, const void *b);

struct sce_map_layout {
    uint32_t capacity;
    size_t slot_size;
    size_t key_offset;
    size_t key_size;
    size_t value_offset;
    size_t value_size;
    size_t index_offset;
    size_t slots_offset;
    size_t absent_offset;
    sce_map_feed_fn feed;
    sce_map_storage_t storage;
    size_t runs_offset;
    size_t generation_offset;
    const sce_map_layout_t *(*owned)(void);
    sce_map_before_fn before;
};

/* The runs a host lent a map (docs/adr/0154, D1), which a lent map holds beside its core:
 * the first of its slots, the first of its index cells (NULL for a map that keeps no
 * index), and how many slots the map may take, its limit, at most its bound. */
typedef struct {
    unsigned char *slots;
    uint32_t *cells;
    uint32_t limit;
} sce_map_runs_t;

/* A lent map's slot across an interface (docs/adr/0154, D2, as amended 2026-12-05): SCE's
 * one generational index, the slot's number from 0 and the generation it had when the
 * name was read. */
typedef sce_slot_index_t sce_map_slot_t;

/* The first member of each map: what it is, the seed it hashes its keys under, the first
 * and the last entry of its order, the first free slot, how many slots it has taken
 * since it was emptied, how many entries it holds, and how many of its index's cells are
 * tombstones. */
typedef struct {
    const sce_map_layout_t *layout;
    sce_map_seed_t seed;
    uint32_t head;
    uint32_t tail;
    uint32_t free;
    uint32_t taken;
    uint32_t live;
    uint32_t tombstones;
} sce_map_core_t;

static inline const sce_map_core_t *sce_map_core_(const void *map) {
    return (const sce_map_core_t *)map;
}

/* The runs a lent map was lent, which its value holds beside its core. */
static inline const sce_map_runs_t *sce_map_runs_of_(const void *map) {
    return (const sce_map_runs_t *)((const unsigned char *)map + sce_map_core_(map)->layout->runs_offset);
}

/* How many entries the map may hold (docs/adr/0154, D1): its bound, or the slots its host
 * lent it, at most its bound. A put of an absent key into a map that holds its limit
 * answers `full`. */
static inline uint32_t sce_map_limit(const void *map) {
    const sce_map_layout_t *layout = sce_map_core_(map)->layout;
    return layout->storage == SCE_MAP_OWNED ? layout->capacity : sce_map_runs_of_(map)->limit;
}

/* How many cells the map's index has: twice its limit, and none for a lent map that keeps
 * no index. */
static inline uint32_t sce_map_cells_(const void *map) {
    return sce_map_core_(map)->layout->storage == SCE_MAP_LENT ? 0u : 2u * sce_map_limit(map);
}

static inline uint32_t *sce_map_index_(void *map) {
    const sce_map_layout_t *layout = sce_map_core_(map)->layout;
    return layout->storage == SCE_MAP_OWNED ? (uint32_t *)((unsigned char *)map + layout->index_offset)
                                            : sce_map_runs_of_(map)->cells;
}

static inline const uint32_t *sce_map_index_of_(const void *map) {
    const sce_map_layout_t *layout = sce_map_core_(map)->layout;
    return layout->storage == SCE_MAP_OWNED ? (const uint32_t *)((const unsigned char *)map + layout->index_offset)
                                            : sce_map_runs_of_(map)->cells;
}

static inline unsigned char *sce_map_slot_(void *map, uint32_t at) {
    const sce_map_layout_t *layout = sce_map_core_(map)->layout;
    unsigned char *first =
        layout->storage == SCE_MAP_OWNED ? (unsigned char *)map + layout->slots_offset : sce_map_runs_of_(map)->slots;
    return first + (size_t)(at - 1u) * layout->slot_size;
}

static inline const unsigned char *sce_map_slot_of_(const void *map, uint32_t at) {
    const sce_map_layout_t *layout = sce_map_core_(map)->layout;
    const unsigned char *first = layout->storage == SCE_MAP_OWNED ? (const unsigned char *)map + layout->slots_offset
                                                                  : (const unsigned char *)sce_map_runs_of_(map)->slots;
    return first + (size_t)(at - 1u) * layout->slot_size;
}

/* The generation the slot `at` of a lent map keeps (docs/adr/0154, D2): how many times
 * the slot was freed, `SCE_SLOT_GENERATION_RETIRED` once it is retired. */
static inline uint64_t *sce_map_generation_(void *map, uint32_t at) {
    return (uint64_t *)(sce_map_slot_(map, at) + sce_map_core_(map)->layout->generation_offset);
}

static inline uint64_t sce_map_generation_of_(const void *map, uint32_t at) {
    return *(const uint64_t *)(sce_map_slot_of_(map, at) + sce_map_core_(map)->layout->generation_offset);
}

static inline sce_map_links_t *sce_map_links_(void *map, uint32_t at) {
    return (sce_map_links_t *)sce_map_slot_(map, at);
}

static inline const sce_map_links_t *sce_map_links_of_(const void *map, uint32_t at) {
    return (const sce_map_links_t *)sce_map_slot_of_(map, at);
}

/* Empty the map, which then takes up to its limit again; its seed and its type stay. A
 * lent map frees every slot it took (docs/adr/0154, D2): the slot of each entry it held
 * moves its generation on, so a slot read for one of them names no entry, and the puts
 * after it take the slots from the first, but a slot retired, which no put takes again.
 * A map that holds its own arrays gives its slots back. */
static inline void sce_map_clear(void *map) {
    sce_map_core_t *core = (sce_map_core_t *)map;
    const uint32_t cells = sce_map_cells_(map);
    uint32_t first_free = SCE_MAP_NO_ENTRY;
    if (cells != 0u) {
        memset(sce_map_index_(map), 0, (size_t)cells * sizeof(uint32_t));
    }
    if (core->layout->storage == SCE_MAP_OWNED) {
        core->taken = 0u;
    } else {
        for (uint32_t at = core->taken; at != SCE_MAP_NO_ENTRY; --at) {
            sce_map_links_t *links = sce_map_links_(map, at);
            uint64_t *generation = sce_map_generation_(map, at);
            if (links->used) {
                links->used = false;
                *generation = sce_slot_generation_next(*generation);
            }
            links->prev = SCE_MAP_NO_ENTRY;
            if (sce_slot_generation_retired(*generation)) {
                links->next = SCE_MAP_NO_ENTRY;
            } else {
                links->next = first_free;
                first_free = at;
            }
        }
    }
    core->head = SCE_MAP_NO_ENTRY;
    core->tail = SCE_MAP_NO_ENTRY;
    core->free = first_free;
    core->live = 0u;
    core->tombstones = 0u;
}

/* Start the storage at `map` as the empty map of the type `layout` describes, its keys
 * hashed under `seed`: a map that holds its own arrays. */
static inline void sce_map_start(void *map, const sce_map_layout_t *layout, sce_map_seed_t seed) {
    sce_map_core_t *core = (sce_map_core_t *)map;
    core->layout = layout;
    core->seed = seed;
    sce_map_clear(map);
    if (layout->value_size != 0u) {
        memset((unsigned char *)map + layout->absent_offset, 0, layout->value_size);
    }
}

/* Start the storage at `map` as the empty lent map of the type `layout` describes, its
 * keys hashed under `seed` (docs/adr/0154, D1): its slots the first `limit` of the
 * `slots_len` slots at `slots` and, for a map that keeps an index, its index the first
 * `2 * limit` of the `cells_len` cells at `cells`, each emptied, its host lending both
 * for the map's life. A limit past the bound, a run of slots shorter than the limit and a
 * run of cells shorter than twice it are refused: the answer is false and `map` is as it
 * was. A limit of 0 lends no slot, and its runs may then be NULL. Whatever an earlier map
 * left in the runs is overwritten: the cells here, and each slot as the map takes it. */
static inline bool sce_map_start_over(void *map, const sce_map_layout_t *layout, sce_map_seed_t seed, void *slots,
                                      size_t slots_len, uint32_t *cells, size_t cells_len, size_t limit) {
    sce_map_core_t *core = (sce_map_core_t *)map;
    sce_map_runs_t *runs;
    if (layout->storage == SCE_MAP_OWNED || limit > layout->capacity || slots_len < limit ||
        (limit != 0u && slots == NULL)) {
        return false;
    }
    if (layout->storage == SCE_MAP_LENT_INDEXED && (cells_len / 2u < limit || (limit != 0u && cells == NULL))) {
        return false;
    }
    core->layout = layout;
    core->seed = seed;
    core->taken = 0u;
    runs = (sce_map_runs_t *)((unsigned char *)map + layout->runs_offset);
    runs->slots = (unsigned char *)slots;
    runs->cells = layout->storage == SCE_MAP_LENT_INDEXED ? cells : NULL;
    runs->limit = (uint32_t)limit;
    sce_map_clear(map);
    if (layout->value_size != 0u) {
        memset((unsigned char *)map + layout->absent_offset, 0, layout->value_size);
    }
    return true;
}

/* How many entries the map holds, a `uint32` as a list's length is (`len(m)`). */
static inline uint32_t sce_map_count(const void *map) {
    return sce_map_core_(map)->live;
}

/* The position of the first entry in the map's order, or `SCE_MAP_NO_ENTRY`. */
static inline uint32_t sce_map_first(const void *map) {
    return sce_map_core_(map)->head;
}

/* The position of the entry after the one at `at`, or `SCE_MAP_NO_ENTRY` after the last. */
static inline uint32_t sce_map_next(const void *map, uint32_t at) {
    return sce_map_links_of_(map, at)->next;
}

/* The key of the entry at `at`. */
static inline const void *sce_map_key_at(const void *map, uint32_t at) {
    return sce_map_slot_of_(map, at) + sce_map_core_(map)->layout->key_offset;
}

/* The value of the entry at `at`. */
static inline const void *sce_map_value_at(const void *map, uint32_t at) {
    return sce_map_slot_of_(map, at) + sce_map_core_(map)->layout->value_offset;
}

/* What a probe of the index found for a key: the key, at a cell and a position; or not
 * the key and the cell a put takes for it; or not the key and no cell for it. */
typedef struct {
    size_t cell;
    uint32_t at;
    bool found;
    bool room;
} sce_map_probe_t;

/* Where `key`, written by `feed`, of hash `hash`, is in the index of `map`, or the cell a
 * put of it takes: the first tombstone the probe passed, or the empty cell it ended at. */
static inline sce_map_probe_t sce_map_probe_(const void *map, const void *key, sce_map_feed_fn feed, uint64_t hash) {
    const sce_map_layout_t *layout = sce_map_core_(map)->layout;
    const uint32_t cells = sce_map_cells_(map);
    const uint32_t *held_at = sce_map_index_of_(map);
    sce_map_probe_t probe;
    size_t cell = sce_map_home(hash, cells);
    bool vacant = false;
    size_t vacant_cell = 0u;
    probe.cell = 0u;
    probe.at = SCE_MAP_NO_ENTRY;
    probe.found = false;
    probe.room = false;
    for (uint32_t step = 0u; step < cells; ++step) {
        const uint32_t held = held_at[cell];
        if (held == SCE_MAP_CELL_EMPTY) {
            probe.cell = vacant ? vacant_cell : cell;
            probe.room = true;
            return probe;
        }
        if (held == SCE_MAP_CELL_TOMBSTONE) {
            if (!vacant) {
                vacant = true;
                vacant_cell = cell;
            }
        } else if (sce_map_links_of_(map, held)->hash == hash &&
                   sce_map_same_key(sce_map_key_at(map, held), layout->feed, key, feed)) {
            probe.cell = cell;
            probe.at = held;
            probe.found = true;
            return probe;
        }
        cell = cell + 1u == cells ? 0u : cell + 1u;
    }
    probe.cell = vacant_cell;
    probe.room = vacant;
    return probe;
}

/* Where `key`, written by `feed`, is in `map`, and in `hash` the hash a put of it keeps:
 * the probe of the index for a map that keeps one, and for a lent map that keeps none
 * (docs/adr/0154, D1) a walk of its order comparing the key with each key the map holds,
 * no key hashed, an absent key then always with room. */
static inline sce_map_probe_t sce_map_find_(const void *map, const void *key, sce_map_feed_fn feed, uint64_t *hash) {
    const sce_map_core_t *core = sce_map_core_(map);
    if (core->layout->storage == SCE_MAP_LENT) {
        sce_map_probe_t probe;
        probe.cell = 0u;
        probe.at = SCE_MAP_NO_ENTRY;
        probe.found = false;
        probe.room = true;
        *hash = 0u;
        for (uint32_t at = core->head; at != SCE_MAP_NO_ENTRY; at = sce_map_links_of_(map, at)->next) {
            if (sce_map_same_key(sce_map_key_at(map, at), core->layout->feed, key, feed)) {
                probe.at = at;
                probe.found = true;
                return probe;
            }
        }
        return probe;
    }
    *hash = sce_map_hash(core->seed, key, feed);
    return sce_map_probe_(map, key, feed, *hash);
}

/* The index again, every entry at the first cell its stored hash probes free, and no
 * tombstone left. */
static inline void sce_map_rebuild_(void *map) {
    sce_map_core_t *core = (sce_map_core_t *)map;
    const uint32_t cells = sce_map_cells_(map);
    uint32_t *held_at = sce_map_index_(map);
    memset(held_at, 0, (size_t)cells * sizeof(uint32_t));
    core->tombstones = 0u;
    for (uint32_t at = core->head; at != SCE_MAP_NO_ENTRY; at = sce_map_links_(map, at)->next) {
        size_t cell = sce_map_home(sce_map_links_(map, at)->hash, cells);
        while (held_at[cell] != SCE_MAP_CELL_EMPTY) {
            cell = cell + 1u == cells ? 0u : cell + 1u;
        }
        held_at[cell] = at;
    }
}

/* What a search of a map found for a key (docs/adr/0161, D2): the position of the key's
 * entry, or, the key absent, the cell of the index a put of it takes and the hash that put
 * keeps, or that the map has no cell for it. A read and a put through it search the map no
 * more, which is right while nothing between them can move the key's entry or change
 * whether the key is held: a generated algorithm makes a search once only where the build
 * has proved that (D1), and a put through it leaves it naming the entry. */
typedef struct {
    sce_map_probe_t probe;
    uint64_t hash;
} sce_map_search_t;

/* The search of `map` for `key`, written by `feed` (NULL for the map's own), made once
 * (docs/adr/0161, D2): every read and put of the key it reaches goes through what it found. */
static inline sce_map_search_t sce_map_find(const void *map, const void *key, sce_map_feed_fn feed) {
    const sce_map_core_t *core = sce_map_core_(map);
    const sce_map_feed_fn by = feed != NULL ? feed : core->layout->feed;
    sce_map_search_t search;
    search.probe = sce_map_find_(map, key, by, &search.hash);
    return search;
}

/* Whether the key `search` was made for is a key of the map it searched (`has(m, k)` through
 * the search, docs/adr/0161, D3). */
static inline bool sce_map_found_holds(sce_map_search_t search) {
    return search.probe.found;
}

/* Whether `key`, written by `feed`, is a key of `map` (`has(m, k)`). A `feed` of NULL is
 * the map's own: `key` is a value of its key's type. */
static inline bool sce_map_holds(const void *map, const void *key, sce_map_feed_fn feed) {
    return sce_map_found_holds(sce_map_find(map, key, feed));
}

/* The value at a key, or the zero value the map holds for a key it does not: whether the
 * key was found, which `sce_map_lookup_take` reads. */
typedef struct {
    const void *value;
    bool found;
} sce_map_found_t;

/* The value of `map` at the key `search` was made for, read where the search found it, or
 * the map's zero value where it found the key absent (`m[k]` through the search,
 * docs/adr/0161, D3): what `sce_map_lookup` answers for the same key. */
static inline sce_map_found_t sce_map_found_lookup(const void *map, sce_map_search_t search) {
    const sce_map_core_t *core = sce_map_core_(map);
    sce_map_found_t found;
    found.found = search.probe.found;
    found.value = search.probe.found ? sce_map_value_at(map, search.probe.at)
                                     : (const void *)((const unsigned char *)map + core->layout->absent_offset);
    return found;
}

/* The value of `map` at `key`, written by `feed` (NULL for the map's own) (`m[k]`). */
static inline sce_map_found_t sce_map_lookup(const void *map, const void *key, sce_map_feed_fn feed) {
    return sce_map_found_lookup(map, sce_map_find(map, key, feed));
}

/* The value of `map` at `key`, written by `feed` (NULL for the map's own), to be written
 * where the map holds it, or NULL for a key the map does not hold: what a write into a value
 * the map holds, a map, a list or a record's field, is made through (docs/adr/0108, D12
 * item 2). The index, the order and the free list are not touched, so the entry keeps its
 * slot and its place, and no value passes through the caller's frame. */
static inline void *sce_map_value_mut(void *map, const void *key, sce_map_feed_fn feed) {
    const sce_map_core_t *core = sce_map_core_(map);
    const sce_map_feed_fn by = feed != NULL ? feed : core->layout->feed;
    uint64_t hash;
    const sce_map_probe_t probe = sce_map_find_(map, key, by, &hash);
    if (!probe.found) {
        return NULL;
    }
    return sce_map_slot_(map, probe.at) + core->layout->value_offset;
}

/* The value `found` holds: a key that was not found fails the read `out-of-range`, as an
 * index outside a list does, and gives the map's zero value beside the failure. */
static inline const void *sce_map_lookup_take(sce_forge_algorithm_failure_t *failure, sce_map_found_t found) {
    if (!found.found) {
        sce_forge_algorithm_fail(failure, SCE_FORGE_ALGORITHM_OUT_OF_RANGE);
    }
    return found.value;
}

/* The value `found` holds, for a read whose key the build proved present (an algorithm that
 * does not declare `may-fail` reads a map at a key only where `has` holds it, docs/adr/0108,
 * D6 item 2): no failure is recorded, since none can happen. */
static inline const void *sce_map_lookup_found(sce_map_found_t found) {
    return found.value;
}

/* The value a read at a key gives, typed as the map holds its values: `found`, the
 * pointer `sce_map_lookup_take` answered, read as a value of the map `map` names. C code
 * only, and `map` is read for its type alone. */
#define SCE_MAP_VALUE_OF(map, found) (*(const __typeof__((map).slots[0].value) *)(found))

/* The value a read at a key gives, read as a value of the type `V`: what a map is read as
 * where it is reached through the address of its storage, which names no type of its bound
 * (an algorithm's map parameter, which views the map of any bound its caller lends, its values
 * held in the type the algorithm names, docs/adr/0108, D6 items 1 and 4). C code only. */
#define SCE_MAP_VALUE_AS(V, found) (*(const V *)(found))

/* The position `key`, a key as `map` holds it and one it does not hold yet in its order,
 * takes in the order the map's type names (docs/adr/0207, D5): the first position whose key
 * `key` is before, and the end where it is before none, found by halving the positions, one
 * call of the comparison for each probe. The answer is a position of the order or its end
 * whatever the comparison answers. */
static inline uint32_t sce_map_place_of_(const void *map, const void *key) {
    const sce_map_core_t *core = sce_map_core_(map);
    uint32_t low = 0u;
    uint32_t high = core->live;
    while (low < high) {
        const uint32_t middle = low + (high - low) / 2u;
        const uint32_t held = sce_map_links_of_(map, middle + 1u)->prev;
        if (core->layout->before(key, sce_map_slot_of_(map, held) + core->layout->key_offset)) {
            high = middle;
        } else {
            low = middle + 1u;
        }
    }
    return low;
}

/* Link the slot `at`, just taken, at the position `place` of the order of a map whose type
 * names its order, which holds its `live` entries before it (docs/adr/0207, D5): the
 * positions from `place` on move up by one, the position takes the slot, and the slot is
 * linked between the entries that now stand before and after it. `place` is at most the
 * count of the entries, and the map has taken more slots than that, the one at `at` among
 * them. */
static inline void sce_map_place_(void *map, uint32_t at, uint32_t place) {
    sce_map_core_t *core = (sce_map_core_t *)map;
    const uint32_t live = core->live;
    const uint32_t prior = place == 0u ? SCE_MAP_NO_ENTRY : sce_map_links_(map, place)->prev;
    const uint32_t after = place >= live ? SCE_MAP_NO_ENTRY : sce_map_links_(map, place + 1u)->prev;
    for (uint32_t position = live; position > place; --position) {
        sce_map_links_(map, position + 1u)->prev = sce_map_links_(map, position)->prev;
    }
    sce_map_links_(map, place + 1u)->prev = at;
    sce_map_links_(map, at)->next = after;
    if (prior == SCE_MAP_NO_ENTRY) {
        core->head = at;
    } else {
        sce_map_links_(map, prior)->next = at;
    }
    if (after == SCE_MAP_NO_ENTRY) {
        core->tail = at;
    }
}

/* Take the slot `at` out of the order of a map whose type names its order, which holds its
 * `live` entries with it (docs/adr/0207, D5): its position is found by a scan of the
 * positions for its number, which compares integers and calls no comparison, the positions
 * after it move down by one, and the entries that stood before and after it are linked to
 * each other. */
static inline void sce_map_unplace_(void *map, uint32_t at) {
    sce_map_core_t *core = (sce_map_core_t *)map;
    const uint32_t live = core->live;
    const uint32_t after = sce_map_links_(map, at)->next;
    uint32_t place = 0u;
    uint32_t prior;
    while (place < live && sce_map_links_(map, place + 1u)->prev != at) {
        ++place;
    }
    /* Every entry the map holds stands at one position, which the put that inserted it gave
     * it. */
    if (place >= live) {
        return;
    }
    prior = place == 0u ? SCE_MAP_NO_ENTRY : sce_map_links_(map, place)->prev;
    for (uint32_t position = place; position + 1u < live; ++position) {
        sce_map_links_(map, position + 1u)->prev = sce_map_links_(map, position + 2u)->prev;
    }
    sce_map_links_(map, live)->prev = SCE_MAP_NO_ENTRY;
    if (prior == SCE_MAP_NO_ENTRY) {
        core->head = after;
    } else {
        sce_map_links_(map, prior)->next = after;
    }
    if (after == SCE_MAP_NO_ENTRY) {
        core->tail = prior;
    }
}

/* The position of the slot of the key at `key`, of `key_size` bytes, and in `outcome` what
 * a put of it does: a key that is present keeps its slot and its place, and one that is
 * absent takes a slot, its key written and its value as the slot held it, while the map
 * holds fewer than its limit: linked last in a map of the put order, and in a map whose
 * type names its order at the place a binary search under its comparison finds
 * (`sce_map_place_of_`, docs/adr/0207, D5), or last without a call of the comparison
 * where `last` says the key stands after every key the map holds (`sce_map_assign`). Into
 * a full map an absent key is not put, the map is as it was, no comparison is called, and
 * the position is `SCE_MAP_NO_ENTRY`. A key smaller than the map's own is a text buffer of a
 * smaller bound, which the map's buffer holds with its rest zero, and it is as the map
 * holds it that the comparison is handed it. A lent map's slot taken for the first time
 * starts at generation 0, whatever an earlier map left in it, and one taken from the free
 * list keeps the generation its free moved it to. `probe` and `hash` are what the search of
 * the key found (`sce_map_find_`), with nothing between that moved an entry or the index. */
static inline uint32_t sce_map_enter_found_(void *map, sce_map_probe_t probe, uint64_t hash, const void *key,
                                            size_t key_size, bool last, sce_map_put_outcome_t *outcome) {
    sce_map_core_t *core = (sce_map_core_t *)map;
    const sce_map_layout_t *layout = core->layout;
    const uint32_t limit = sce_map_limit(map);
    uint32_t *held_at = sce_map_index_(map);
    unsigned char *slot;
    sce_map_links_t *links;
    uint32_t at;
    if (probe.found) {
        *outcome = SCE_MAP_PUT_REPLACED;
        return probe.at;
    }
    /* The index is twice the limit and its tombstones never outnumber the live entries, so
     * a map below its limit always has a cell for one more. A lent map whose free list is
     * empty and whose every slot was taken holds a retired slot: it is full below its limit
     * (docs/adr/0154, D2). */
    if (core->live >= limit || !probe.room || (core->free == SCE_MAP_NO_ENTRY && core->taken >= limit)) {
        *outcome = SCE_MAP_PUT_FULL;
        return SCE_MAP_NO_ENTRY;
    }
    /* A slot taken from the free list keeps its `prev`, which in a map whose type names its
     * order is a position of that order and no link of the slot's own; one taken for the
     * first time stands past every position the map holds. */
    if (core->free != SCE_MAP_NO_ENTRY) {
        at = core->free;
        core->free = sce_map_links_(map, at)->next;
    } else {
        core->taken += 1u;
        at = core->taken;
        sce_map_links_(map, at)->prev = SCE_MAP_NO_ENTRY;
        if (layout->storage != SCE_MAP_OWNED) {
            *sce_map_generation_(map, at) = 0u;
        }
    }
    slot = sce_map_slot_(map, at);
    links = (sce_map_links_t *)slot;
    links->hash = hash;
    links->next = SCE_MAP_NO_ENTRY;
    links->used = true;
    memset(slot + layout->key_offset, 0, layout->key_size);
    memcpy(slot + layout->key_offset, key, key_size);
    if (layout->before != NULL) {
        sce_map_place_(map, at, last ? core->live : sce_map_place_of_(map, slot + layout->key_offset));
    } else {
        links->prev = core->tail;
        if (core->tail == SCE_MAP_NO_ENTRY) {
            core->head = at;
        } else {
            sce_map_links_(map, core->tail)->next = at;
        }
        core->tail = at;
    }
    if (layout->storage != SCE_MAP_LENT) {
        if (held_at[probe.cell] == SCE_MAP_CELL_TOMBSTONE) {
            core->tombstones -= 1u;
        }
        held_at[probe.cell] = at;
    }
    core->live += 1u;
    *outcome = SCE_MAP_PUT_INSERTED;
    return at;
}

/* `sce_map_enter_found_` of the key the map is searched for here. */
static inline uint32_t sce_map_enter_(void *map, const void *key, size_t key_size, bool last,
                                      sce_map_put_outcome_t *outcome) {
    uint64_t hash;
    const sce_map_probe_t probe = sce_map_find_(map, key, sce_map_core_(map)->layout->feed, &hash);
    return sce_map_enter_found_(map, probe, hash, key, key_size, last, outcome);
}

/* Write `value`, of `value_size` bytes, as the value of the entry at the position `at`, its
 * rest zero; a set's entry carries none. */
static inline void sce_map_write_value_(void *map, uint32_t at, const void *value, size_t value_size) {
    const sce_map_layout_t *layout = sce_map_core_(map)->layout;
    if (layout->value_size != 0u) {
        unsigned char *slot = sce_map_slot_(map, at);
        memset(slot + layout->value_offset, 0, layout->value_size);
        memcpy(slot + layout->value_offset, value, value_size);
    }
}

/* The slot `sce_map_enter_` answers the position of, or NULL for none. */
static inline unsigned char *sce_map_entry_(void *map, const void *key, size_t key_size, bool last,
                                            sce_map_put_outcome_t *outcome) {
    const uint32_t at = sce_map_enter_(map, key, key_size, last, outcome);
    return at == SCE_MAP_NO_ENTRY ? NULL : sce_map_slot_(map, at);
}

/* `sce_map_put_entry`, the key linked as `sce_map_enter_` links it: at its place in the
 * map's order, or last where `last` says it stands after every key the map holds. */
static inline void *sce_map_put_entry_(void *map, const void *key, size_t key_size, bool last,
                                       sce_map_put_outcome_t *outcome) {
    const sce_map_layout_t *layout = sce_map_core_(map)->layout;
    unsigned char *slot = sce_map_entry_(map, key, key_size, last, outcome);
    if (slot == NULL) {
        return NULL;
    }
    memset(slot + layout->value_offset, 0, layout->value_size);
    return slot + layout->value_offset;
}

/* `sce_map_put`, the key linked as `sce_map_enter_` links it: at its place in the map's
 * order, or last where `last` says it stands after every key the map holds. */
static inline sce_map_put_outcome_t sce_map_put_(void *map, const void *key, size_t key_size, const void *value,
                                                 size_t value_size, bool last) {
    sce_map_put_outcome_t outcome;
    const uint32_t at = sce_map_enter_(map, key, key_size, last, &outcome);
    if (at != SCE_MAP_NO_ENTRY) {
        sce_map_write_value_(map, at, value, value_size);
    }
    return outcome;
}

/* Put the key at `key`, of `key_size` bytes, with the zero value, and answer where that
 * value is held, for the caller to write it there (docs/adr/0108, D12 items 2 and 4): a key
 * that is present keeps its place and its value is made zero, and one that is absent goes
 * last, or at its place in the order the map's type names (docs/adr/0207, D4), while the
 * map holds fewer than its bound. Into a full map an absent key is not put, the map is as
 * it was, and the answer is NULL. `outcome`, which is not NULL, takes what the put did, as
 * `sce_map_put` answers it. No value passes through the caller's frame, so a value of any
 * bound is put where the map holds it. A value that is a map or a set is started by the
 * `prefix##_put_entry` `SCE_MAP_NESTED_DECLARE` declares, which calls this. */
static inline void *sce_map_put_entry(void *map, const void *key, size_t key_size, sce_map_put_outcome_t *outcome) {
    return sce_map_put_entry_(map, key, key_size, false, outcome);
}

/* Put the key at `key`, of `key_size` bytes, with the value at `value`, of `value_size`:
 * a key that is present keeps its place and takes the value, and one that is absent goes
 * last, or at its place in the order the map's type names (docs/adr/0207, D4), while the
 * map holds fewer than its bound. Into a full map an absent key is not put, and the map is
 * as it was. A key or a value smaller than the map's own is a text buffer of a smaller
 * bound, which the map's buffer holds with its rest zero. */
static inline sce_map_put_outcome_t sce_map_put(void *map, const void *key, size_t key_size, const void *value,
                                                size_t value_size) {
    return sce_map_put_(map, key, key_size, value, value_size, false);
}

/* `sce_map_put` of the key `search` was made for (docs/adr/0161, D2), at `key`, of `key_size`
 * bytes, through what the search found and with no search again: a key it found takes the
 * value at its position, and one it found absent is put with the hash it kept at the cell it
 * found, while the map holds fewer than its limit. A put that puts the key leaves `search`
 * naming its entry, so a read or a put through it after reads that entry; into a full map an
 * absent key is not put, and the map and `search` are as they were. */
static inline sce_map_put_outcome_t sce_map_put_found(void *map, sce_map_search_t *search, const void *key,
                                                      size_t key_size, const void *value, size_t value_size) {
    sce_map_put_outcome_t outcome;
    const uint32_t at = sce_map_enter_found_(map, search->probe, search->hash, key, key_size, false, &outcome);
    if (at == SCE_MAP_NO_ENTRY) {
        return outcome;
    }
    sce_map_write_value_(map, at, value, value_size);
    search->probe.at = at;
    search->probe.found = true;
    return outcome;
}

/* Take the entry at `key`, written by `feed` (NULL for the map's own), out of the map, the
 * others keeping their order and their slots; a key that is absent leaves the map as it
 * was. No comparison is called (docs/adr/0207, D4). */
static inline sce_map_remove_outcome_t sce_map_remove(void *map, const void *key, sce_map_feed_fn feed) {
    sce_map_core_t *core = (sce_map_core_t *)map;
    const sce_map_storage_t storage = core->layout->storage;
    const sce_map_feed_fn by = feed != NULL ? feed : core->layout->feed;
    uint64_t hash;
    const sce_map_probe_t probe = sce_map_find_(map, key, by, &hash);
    sce_map_links_t *links;
    if (!probe.found) {
        return SCE_MAP_REMOVE_ABSENT;
    }
    if (storage != SCE_MAP_LENT) {
        sce_map_index_(map)[probe.cell] = SCE_MAP_CELL_TOMBSTONE;
        core->tombstones += 1u;
    }
    links = sce_map_links_(map, probe.at);
    if (core->layout->before != NULL) {
        sce_map_unplace_(map, probe.at);
    } else {
        if (links->prev == SCE_MAP_NO_ENTRY) {
            core->head = links->next;
        } else {
            sce_map_links_(map, links->prev)->next = links->next;
        }
        if (links->next == SCE_MAP_NO_ENTRY) {
            core->tail = links->prev;
        } else {
            sce_map_links_(map, links->next)->prev = links->prev;
        }
        links->prev = SCE_MAP_NO_ENTRY;
    }
    links->used = false;
    links->next = core->free;
    core->free = probe.at;
    /* A lent map's slot moves its generation on as it is freed (docs/adr/0154, D2), and one
     * that reaches the retired generation goes on no list, never taken again. */
    if (storage != SCE_MAP_OWNED) {
        uint64_t *generation = sce_map_generation_(map, probe.at);
        *generation = sce_slot_generation_next(*generation);
        if (sce_slot_generation_retired(*generation)) {
            core->free = links->next;
            links->next = SCE_MAP_NO_ENTRY;
        }
    }
    core->live -= 1u;
    if (storage != SCE_MAP_LENT && core->tombstones > core->live) {
        sce_map_rebuild_(map);
    }
    return SCE_MAP_REMOVE_REMOVED;
}

/* The slot the entry at the position `at` of a lent map is held in (docs/adr/0154, D2), or
 * no slot (`sce_slot_index_none`) for `SCE_MAP_NO_ENTRY` and for a map that holds its own
 * arrays, whose slots keep no generation. */
static inline sce_map_slot_t sce_map_slot_at(const void *map, uint32_t at) {
    if (at == SCE_MAP_NO_ENTRY || sce_map_core_(map)->layout->storage == SCE_MAP_OWNED) {
        return sce_slot_index_none();
    }
    return sce_slot_index(at - 1u, sce_map_generation_of_(map, at));
}

/* The slot of the entry at `key`, written by `feed` (NULL for the map's own), in a lent
 * map (docs/adr/0154, D2), or no slot where the map does not hold it. */
static inline sce_map_slot_t sce_map_slot_of(const void *map, const void *key, sce_map_feed_fn feed) {
    const sce_map_feed_fn by = feed != NULL ? feed : sce_map_core_(map)->layout->feed;
    uint64_t hash;
    const sce_map_probe_t probe = sce_map_find_(map, key, by, &hash);
    return probe.found ? sce_map_slot_at(map, probe.at) : sce_slot_index_none();
}

/* The position of the entry held in `slot` of a lent map (docs/adr/0154, D2), which
 * `sce_map_key_at` and `sce_map_value_at` read, or `SCE_MAP_NO_ENTRY` where the slot holds
 * no entry, holds one put after the entry `slot` was read for (its generation has moved
 * since), or names no slot the map took. */
static inline uint32_t sce_map_at_slot(const void *map, sce_map_slot_t slot) {
    const sce_map_core_t *core = sce_map_core_(map);
    uint32_t at;
    if (core->layout->storage == SCE_MAP_OWNED || slot.slot >= core->taken) {
        return SCE_MAP_NO_ENTRY;
    }
    at = slot.slot + 1u;
    if (sce_map_generation_of_(map, at) != slot.generation || !sce_map_links_of_(map, at)->used) {
        return SCE_MAP_NO_ENTRY;
    }
    return at;
}

/* `sce_map_put` of a lent map, answering in `slot` the slot the key's entry is held in
 * after it (docs/adr/0154, D2): the slot it was put in, or the one it stands in where its
 * value was replaced; no slot with `SCE_MAP_PUT_FULL`. */
static inline sce_map_put_outcome_t sce_map_put_slot(void *map, const void *key, size_t key_size, const void *value,
                                                     size_t value_size, sce_map_slot_t *slot) {
    const sce_map_layout_t *layout = sce_map_core_(map)->layout;
    sce_map_put_outcome_t outcome;
    const uint32_t at = sce_map_enter_(map, key, key_size, false, &outcome);
    if (at != SCE_MAP_NO_ENTRY && layout->value_size != 0u) {
        unsigned char *held = sce_map_slot_(map, at);
        memset(held + layout->value_offset, 0, layout->value_size);
        memcpy(held + layout->value_offset, value, value_size);
    }
    *slot = sce_map_slot_at(map, at);
    return outcome;
}

/* `to` takes the entries of `from` whole, in its order, each key and value as `from` holds
 * it, under the seed `to` was started with (docs/adr/0108, D2): what an `<assign>` of one
 * map variable to another writes. The build held `from` to a type `to`'s fits (a bound no
 * larger, each text of a bound no larger, and the one order, docs/adr/0207, D1), so no entry
 * is refused and each stands after those taken before it: an entry is linked last whatever
 * the order, and no comparison is called. A map whose value is a map is taken whole by the
 * `prefix##_assign` `SCE_MAP_NESTED_DECLARE` declares, which draws each inner map's seed from
 * `to`'s. */
static inline void sce_map_assign(void *to, const void *from) {
    const sce_map_layout_t *held = sce_map_core_(from)->layout;
    if (to == from) {
        return;
    }
    sce_map_clear(to);
    for (uint32_t at = sce_map_first(from); at != SCE_MAP_NO_ENTRY; at = sce_map_next(from, at)) {
        (void)sce_map_put_(to, sce_map_key_at(from, at), held->key_size, sce_map_value_at(from, at), held->value_size,
                           true);
    }
}

/* `to`, storage of the type of `from`, takes the entries of `from` in its order, for a walk
 * and nothing else: the walk a `<foreach>` makes over the map as it was when it began, whose
 * body writes the map (docs/adr/0108, D6 item 3; §scxml-4.6). Its index is not copied, so
 * `to` is read through its order alone. The copy of a lent map is kept in the map of the
 * same key, value and bound that holds its own arrays (`prefix##_t`, docs/adr/0154, D3),
 * which `to` is then storage of. */
static inline void sce_map_copy_for_walk(void *to, const void *from) {
    const sce_map_core_t *core = sce_map_core_(from);
    const sce_map_layout_t *layout = core->layout;
    memcpy(to, from, sizeof(sce_map_core_t));
    if (layout->storage == SCE_MAP_OWNED) {
        if (core->taken != 0u) {
            memcpy((unsigned char *)to + layout->slots_offset, (const unsigned char *)from + layout->slots_offset,
                   (size_t)core->taken * layout->slot_size);
        }
        return;
    }
    /* A lent map is copied into the map of its key, value and bound that holds its own
     * arrays (docs/adr/0154, D3): each slot it took at its own position, its links, key and
     * value and not its generation, which the copy, naming no slot, does not keep. */
    {
        const sce_map_layout_t *owned = layout->owned();
        ((sce_map_core_t *)to)->layout = owned;
        ((sce_map_core_t *)to)->tombstones = 0u;
        for (uint32_t at = 1u; at <= core->taken; ++at) {
            const unsigned char *held = sce_map_slot_of_(from, at);
            unsigned char *copy = (unsigned char *)to + owned->slots_offset + (size_t)(at - 1u) * owned->slot_size;
            memcpy(copy, held, sizeof(sce_map_links_t));
            memcpy(copy + owned->key_offset, held + layout->key_offset, layout->key_size);
            if (layout->value_size != 0u) {
                memcpy(copy + owned->value_offset, held + layout->value_offset, layout->value_size);
            }
        }
    }
}

/* The layout of a lent map type `prefix##_lent_t` of the bound `B`, its slots of
 * `prefix##_lent_slot_t`, kept in the storage `STORAGE` (docs/adr/0154, D1): the function
 * `name` that answers it. A set's value is of size 0 at offset 0. `BEFORE` is the comparison
 * the type names its order by (docs/adr/0207, D1), NULL for the order of the puts. */
#define SCE_MAP_LENT_LAYOUT_(name, prefix, B, STORAGE, KEY_SIZE, VALUE_OFFSET, VALUE_SIZE, ABSENT_OFFSET, FEED,        \
                             BEFORE)                                                                                   \
    static inline const sce_map_layout_t *name(void) {                                                                 \
        static const sce_map_layout_t layout = {(uint32_t)(B),                                                         \
                                                sizeof(prefix##_lent_slot_t),                                          \
                                                offsetof(prefix##_lent_slot_t, key),                                   \
                                                KEY_SIZE,                                                              \
                                                VALUE_OFFSET,                                                          \
                                                VALUE_SIZE,                                                            \
                                                0u,                                                                    \
                                                0u,                                                                    \
                                                ABSENT_OFFSET,                                                         \
                                                FEED,                                                                  \
                                                STORAGE,                                                               \
                                                offsetof(prefix##_lent_t, runs),                                       \
                                                offsetof(prefix##_lent_slot_t, generation),                            \
                                                prefix##_layout,                                                       \
                                                BEFORE};                                                               \
        return &layout;                                                                                                \
    }

/* The types of a map of at most `B` entries of a key of `K` and a value of `V`, and the
 * functions every map of them has, whatever its value: what `SCE_MAP_DECLARE` and
 * `SCE_MAP_NESTED_DECLARE` declare alike. Beside the map that holds its own arrays,
 * `prefix##_t`, the map whose host lends its slots (docs/adr/0154, D1), `prefix##_lent_t`:
 * its core, the runs it was lent and the value a read at an absent key gives, and no slot,
 * its slots `prefix##_lent_slot_t` in the host's run, each keeping its generation (D2). Each
 * is walked in the order of the comparison `BEFORE` (docs/adr/0207, D1), or, for NULL, in
 * the order its keys were first put. Each function that takes a key by type takes it as
 * `KEY_PARAM` and reaches its bytes at `KEY_AT`. */
#define SCE_MAP_TYPE_(prefix, K, V, B, FEED, BEFORE, KEY_PARAM, KEY_AT)                                                \
    SCE_STATIC_ASSERT((B) >= 1u && (B) <= 0x7fffffffu, "a map's bound is at least 1 and twice it 32 bits");            \
    typedef struct {                                                                                                   \
        sce_map_links_t links;                                                                                         \
        K key;                                                                                                         \
        V value;                                                                                                       \
    } prefix##_slot_t;                                                                                                 \
    typedef struct {                                                                                                   \
        sce_map_core_t core;                                                                                           \
        uint32_t index[2u * (B)];                                                                                      \
        prefix##_slot_t slots[B];                                                                                      \
        V absent;                                                                                                      \
    } prefix##_t;                                                                                                      \
    /* A slot of a run a host lends a map of this type: the slot of `prefix##_t` and the                               \
     * generation the slot keeps. */                                                                                   \
    typedef struct {                                                                                                   \
        sce_map_links_t links;                                                                                         \
        uint64_t generation;                                                                                           \
        K key;                                                                                                         \
        V value;                                                                                                       \
    } prefix##_lent_slot_t;                                                                                            \
    typedef struct {                                                                                                   \
        sce_map_core_t core;                                                                                           \
        sce_map_runs_t runs;                                                                                           \
        V absent;                                                                                                      \
    } prefix##_lent_t;                                                                                                 \
    /* What a host reads: the slots, the position of the first entry (0 for none), and how                             \
     * many entries there are. The entry at position `p` is `entries[p - 1]`, and its                                  \
     * `links.next` is the position of the entry after it in the map's order, 0 after the last. */                     \
    typedef struct {                                                                                                   \
        const prefix##_slot_t *entries;                                                                                \
        uint32_t first;                                                                                                \
        size_t len;                                                                                                    \
    } prefix##_view_t;                                                                                                 \
    static inline const sce_map_layout_t *prefix##_layout(void) {                                                      \
        static const sce_map_layout_t layout = {(uint32_t)(B),                                                         \
                                                sizeof(prefix##_slot_t),                                               \
                                                offsetof(prefix##_slot_t, key),                                        \
                                                sizeof(K),                                                             \
                                                offsetof(prefix##_slot_t, value),                                      \
                                                sizeof(V),                                                             \
                                                offsetof(prefix##_t, index),                                           \
                                                offsetof(prefix##_t, slots),                                           \
                                                offsetof(prefix##_t, absent),                                          \
                                                FEED,                                                                  \
                                                SCE_MAP_OWNED,                                                         \
                                                0u,                                                                    \
                                                0u,                                                                    \
                                                prefix##_layout,                                                       \
                                                BEFORE};                                                               \
        return &layout;                                                                                                \
    }                                                                                                                  \
    SCE_MAP_LENT_LAYOUT_(prefix##_lent_layout, prefix, B, SCE_MAP_LENT, sizeof(K),                                     \
                         offsetof(prefix##_lent_slot_t, value), sizeof(V), offsetof(prefix##_lent_t, absent), FEED,    \
                         BEFORE)                                                                                       \
    SCE_MAP_LENT_LAYOUT_(prefix##_lent_indexed_layout, prefix, B, SCE_MAP_LENT_INDEXED, sizeof(K),                     \
                         offsetof(prefix##_lent_slot_t, value), sizeof(V), offsetof(prefix##_lent_t, absent), FEED,    \
                         BEFORE)                                                                                       \
    /* `sce_map_value_mut`: the value at `key`, written by `feed` (NULL for the map's own), or NULL. */                \
    static inline V *prefix##_value_mut(prefix##_t *map, const void *key, sce_map_feed_fn feed) {                      \
        return (V *)sce_map_value_mut(map, key, feed);                                                                 \
    }                                                                                                                  \
    static inline sce_map_remove_outcome_t prefix##_remove(prefix##_t *map, KEY_PARAM) {                               \
        return sce_map_remove(map, KEY_AT, NULL);                                                                      \
    }                                                                                                                  \
    static inline sce_map_remove_outcome_t prefix##_lent_remove(prefix##_lent_t *map, KEY_PARAM) {                     \
        return sce_map_remove(map, KEY_AT, NULL);                                                                      \
    }                                                                                                                  \
    static inline prefix##_view_t prefix##_view(const prefix##_t *map) {                                               \
        prefix##_view_t view;                                                                                          \
        view.entries = map->slots;                                                                                     \
        view.first = map->core.head;                                                                                   \
        view.len = map->core.live;                                                                                     \
        return view;                                                                                                   \
    }

/* The functions that make a lent map of a type `SCE_MAP_TYPE_` or `SCE_SET_DECLARE` declared
 * (docs/adr/0154, D1): over the first `c` of the `len` slots at `slots` its host lends for
 * the map's life, with no index (`prefix##_init_over`), or with the first `2 * c` of the
 * `cells_len` index cells at `cells` (`prefix##_init_over_indexed`), the map's keys hashed
 * under `seed`. A `c` past the bound, a run of slots shorter than `c` and a run of cells
 * shorter than `2 * c` are refused: the answer is false and the map is as it was. `START`
 * is what then starts the value a read at an absent key gives, nothing for a map of values
 * that are not maps. */
#define SCE_MAP_LENT_INIT_(prefix, START)                                                                              \
    static inline bool prefix##_init_over(prefix##_lent_t *map, sce_map_seed_t seed, prefix##_lent_slot_t *slots,      \
                                          size_t len, size_t c) {                                                      \
        if (!sce_map_start_over(map, prefix##_lent_layout(), seed, slots, len, NULL, 0u, c)) {                         \
            return false;                                                                                              \
        }                                                                                                              \
        START;                                                                                                         \
        return true;                                                                                                   \
    }                                                                                                                  \
    static inline bool prefix##_init_over_indexed(prefix##_lent_t *map, sce_map_seed_t seed,                           \
                                                  prefix##_lent_slot_t *slots, size_t len, uint32_t *cells,            \
                                                  size_t cells_len, size_t c) {                                        \
        if (!sce_map_start_over(map, prefix##_lent_indexed_layout(), seed, slots, len, cells, cells_len, c)) {         \
            return false;                                                                                              \
        }                                                                                                              \
        START;                                                                                                         \
        return true;                                                                                                   \
    }

/* The type `prefix##_t` of a map of at most `B` entries, each a key of `K` and a value of `V`,
 * the key's canonical bytes written by `FEED` (a `sce_map_feed_fn`): its slot
 * `prefix##_slot_t`, the view a host reads it through `prefix##_view_t`, and the functions
 * that take its key and value by type. `B` is at least 1, and twice it an array length of
 * 32-bit cells. The value a read at an absent key gives is the zero value the map holds
 * beside its slots. A map whose value is a map or a set is declared with
 * `SCE_MAP_NESTED_DECLARE`, and one whose value is a record that holds a map or a set with
 * `SCE_MAP_HOLDING_DECLARE`, whose empty value is started rather than zero. The lent map of
 * the same key, value and bound, `prefix##_lent_t` (docs/adr/0154), is made by
 * `prefix##_init_over` or `prefix##_init_over_indexed` and put by `prefix##_lent_put`, and
 * `prefix##_lent_put_slot` answers the slot each entry is held in. */
#define SCE_MAP_DECLARE(prefix, K, V, B, FEED) SCE_MAP_ORDERED_DECLARE(prefix, K, V, B, FEED, NULL)

/* `SCE_MAP_DECLARE` of a map walked in the order of the comparison `BEFORE` (a
 * `sce_map_before_fn`, docs/adr/0207, D1), which answers whether one key of `K` is walked
 * before another, each as the map holds it: every type and every function
 * `SCE_MAP_DECLARE` declares, the map and the lent map alike of that order. A put of an
 * absent key takes its place by the comparison, and no other operation calls it (D4). A
 * `BEFORE` of NULL is the order the keys were first put. */
#define SCE_MAP_ORDERED_DECLARE(prefix, K, V, B, FEED, BEFORE)                                                         \
    SCE_MAP_ORDERED_DECLARE_(prefix, K, V, B, FEED, BEFORE, K key, &key)

/* `SCE_MAP_ORDERED_DECLARE` of a key as wide as its bound, a text, a byte string or a record,
 * which each function that takes a key by type takes by a pointer to it, lent for the call
 * (docs/adr/0175, D11). A `BEFORE` of NULL is the order the keys were first put. */
#define SCE_MAP_WIDE_KEY_DECLARE(prefix, K, V, B, FEED, BEFORE)                                                        \
    SCE_MAP_ORDERED_DECLARE_(prefix, K, V, B, FEED, BEFORE, const K *key, key)

/* What `SCE_MAP_ORDERED_DECLARE` and `SCE_MAP_WIDE_KEY_DECLARE` declare, each function that
 * takes a key by type taking it as `KEY_PARAM` and reaching its bytes at `KEY_AT`. */
#define SCE_MAP_ORDERED_DECLARE_(prefix, K, V, B, FEED, BEFORE, KEY_PARAM, KEY_AT)                                     \
    SCE_MAP_TYPE_(prefix, K, V, B, FEED, BEFORE, KEY_PARAM, KEY_AT)                                                    \
    SCE_MAP_LENT_INIT_(prefix, (void)0)                                                                                \
    static inline void prefix##_start(prefix##_t *map, sce_map_seed_t seed) {                                          \
        sce_map_start(map, prefix##_layout(), seed);                                                                   \
    }                                                                                                                  \
    static inline sce_map_put_outcome_t prefix##_put(prefix##_t *map, KEY_PARAM, V value) {                            \
        return sce_map_put(map, KEY_AT, sizeof(K), &value, sizeof(V));                                                 \
    }                                                                                                                  \
    /* `sce_map_put_entry` of a key of `K`: the zero value of the key, to be written in place,                         \
     * or NULL when the map is full. */                                                                                \
    static inline V *prefix##_put_entry(prefix##_t *map, KEY_PARAM, sce_map_put_outcome_t *outcome) {                  \
        return (V *)sce_map_put_entry(map, KEY_AT, sizeof(K), outcome);                                                \
    }                                                                                                                  \
    /* `sce_map_assign` of a map of this type: what a map of maps of this type takes a value by. */                    \
    static inline void prefix##_assign(prefix##_t *to, const prefix##_t *from) {                                       \
        sce_map_assign(to, from);                                                                                      \
    }                                                                                                                  \
    static inline sce_map_put_outcome_t prefix##_lent_put(prefix##_lent_t *map, KEY_PARAM, V value) {                  \
        return sce_map_put(map, KEY_AT, sizeof(K), &value, sizeof(V));                                                 \
    }                                                                                                                  \
    /* `sce_map_put_slot` of a key of `K` and a value of `V`. */                                                       \
    static inline sce_map_put_outcome_t prefix##_lent_put_slot(prefix##_lent_t *map, KEY_PARAM, V value,               \
                                                               sce_map_slot_t *slot) {                                 \
        return sce_map_put_slot(map, KEY_AT, sizeof(K), &value, sizeof(V), slot);                                      \
    }                                                                                                                  \
    static inline V *prefix##_lent_put_entry(prefix##_lent_t *map, KEY_PARAM, sce_map_put_outcome_t *outcome) {        \
        return (V *)sce_map_put_entry(map, KEY_AT, sizeof(K), outcome);                                                \
    }

/* The type `prefix##_t` of a map of at most `B` entries, each a key of `K` and a value of
 * the map or set type `INNER##_t` that `SCE_MAP_DECLARE`, `SCE_MAP_NESTED_DECLARE` or
 * `SCE_SET_DECLARE` declared under the prefix `INNER` (docs/adr/0108, D12), declared as
 * `SCE_MAP_DECLARE` declares a map. Each value it holds is a started map: the value of a
 * key put by `prefix##_put_entry` is started empty under the seed drawn from the outer
 * map's (`sce_map_seed_of_inner`) and written where it stands through
 * `prefix##_value_mut`, the value a read at an absent key gives is a started empty map,
 * itself holding a started empty value at every depth below it, and `prefix##_assign` takes
 * a map of this type whole. No value is put by copy: a map's value is never copied through a
 * frame, and its seed is drawn, not copied. The lent map of the same type is made and put
 * the same way (`prefix##_init_over`, `prefix##_lent_put_entry`). */
#define SCE_MAP_NESTED_DECLARE(prefix, K, INNER, B, FEED)                                                              \
    SCE_MAP_NESTED_ORDERED_DECLARE(prefix, K, INNER, B, FEED, NULL)

/* `SCE_MAP_NESTED_DECLARE` of a map walked in the order of the comparison `BEFORE` of its
 * keys (docs/adr/0207, D1), as `SCE_MAP_ORDERED_DECLARE` declares a map of other values; the
 * order of each value is its own type's. */
#define SCE_MAP_NESTED_ORDERED_DECLARE(prefix, K, INNER, B, FEED, BEFORE)                                              \
    SCE_MAP_NESTED_ORDERED_DECLARE_(prefix, K, INNER, B, FEED, BEFORE, K key, &key)

/* `SCE_MAP_NESTED_ORDERED_DECLARE` of a key as wide as its bound, taken by a pointer to it,
 * as `SCE_MAP_WIDE_KEY_DECLARE` takes one. */
#define SCE_MAP_NESTED_WIDE_KEY_DECLARE(prefix, K, INNER, B, FEED, BEFORE)                                             \
    SCE_MAP_NESTED_ORDERED_DECLARE_(prefix, K, INNER, B, FEED, BEFORE, const K *key, key)

/* What `SCE_MAP_NESTED_ORDERED_DECLARE` and `SCE_MAP_NESTED_WIDE_KEY_DECLARE` declare, a key
 * taken as `KEY_PARAM` and reached at `KEY_AT`. */
#define SCE_MAP_NESTED_ORDERED_DECLARE_(prefix, K, INNER, B, FEED, BEFORE, KEY_PARAM, KEY_AT)                          \
    SCE_MAP_TYPE_(prefix, K, INNER##_t, B, FEED, BEFORE, KEY_PARAM, KEY_AT)                                            \
    SCE_MAP_LENT_INIT_(prefix, INNER##_start(&map->absent, sce_map_seed_of_inner(seed)))                               \
    /* The empty map, the value a read at an absent key gives started empty under the seed                             \
     * drawn from `seed`. */                                                                                           \
    static inline void prefix##_start(prefix##_t *map, sce_map_seed_t seed) {                                          \
        sce_map_start(map, prefix##_layout(), seed);                                                                   \
        INNER##_start(&map->absent, sce_map_seed_of_inner(seed));                                                      \
    }                                                                                                                  \
    /* `sce_map_put_entry` of a key of `K`: the value of the key started empty under the seed                          \
     * drawn from the map's, to be written in place, or NULL when the map is full. */                                  \
    static inline INNER##_t *prefix##_put_entry(prefix##_t *map, KEY_PARAM, sce_map_put_outcome_t *outcome) {          \
        INNER##_t *value = (INNER##_t *)sce_map_put_entry(map, KEY_AT, sizeof(K), outcome);                            \
        if (value != NULL) {                                                                                           \
            INNER##_start(value, sce_map_seed_of_inner(map->core.seed));                                               \
        }                                                                                                              \
        return value;                                                                                                  \
    }                                                                                                                  \
    /* `prefix##_put_entry` of the lent map of this type. */                                                           \
    static inline INNER##_t *prefix##_lent_put_entry(prefix##_lent_t *map, KEY_PARAM,                                  \
                                                     sce_map_put_outcome_t *outcome) {                                 \
        INNER##_t *value = (INNER##_t *)sce_map_put_entry(map, KEY_AT, sizeof(K), outcome);                            \
        if (value != NULL) {                                                                                           \
            INNER##_start(value, sce_map_seed_of_inner(map->core.seed));                                               \
        }                                                                                                              \
        return value;                                                                                                  \
    }                                                                                                                  \
    /* `to` takes the entries of `from` whole, in its order, as `sce_map_assign` takes them:                           \
     * each linked last, with no call of a comparison, and each value into the empty map `to`                          \
     * holds for it under the seed drawn from `to`'s. */                                                               \
    static inline void prefix##_assign(prefix##_t *to, const prefix##_t *from) {                                       \
        if (to == from) {                                                                                              \
            return;                                                                                                    \
        }                                                                                                              \
        sce_map_clear(to);                                                                                             \
        for (uint32_t at = sce_map_first(from); at != SCE_MAP_NO_ENTRY; at = sce_map_next(from, at)) {                 \
            sce_map_put_outcome_t outcome;                                                                             \
            INNER##_t *value =                                                                                         \
                (INNER##_t *)sce_map_put_entry_(to, &from->slots[at - 1u].key, sizeof(K), true, &outcome);             \
            if (value != NULL) {                                                                                       \
                INNER##_start(value, sce_map_seed_of_inner(to->core.seed));                                            \
                INNER##_assign(value, &from->slots[at - 1u].value);                                                    \
            }                                                                                                          \
        }                                                                                                              \
    }

/* The type `prefix##_t` of a map of at most `B` entries, each a key of `K` and a value of
 * `V`, a record that holds a map or a set at any depth (docs/adr/0108, D13 item 2), declared
 * as `SCE_MAP_DECLARE` declares a map. `START` names the function that starts each map and set
 * a record of `V` holds where the record stands, `void START(V *value, sce_map_seed_t seed)`,
 * each under a seed of its own drawn from `seed`. Each value the map holds is a record whose
 * maps are started: the value of a key put by `prefix##_put_entry` is zero but for its maps,
 * each started empty under a seed drawn from the outer map's (`sce_map_seed_of_inner`), and
 * is written where it stands through `prefix##_value_mut`; a record assigned into it whole is
 * a copy that keeps the seeds of the record it copies, a map that holds its own arrays naming
 * no address of its own; and the value a read at an absent key gives is a record of started
 * empty maps, which a read through finds nothing in. No value is put through a frame, so
 * `prefix##_put` is not declared. `prefix##_assign` takes a map of this type whole, each record
 * as `from` holds it. The lent map of the same type is made and put the same way
 * (`prefix##_init_over`, `prefix##_lent_put_entry`). */
#define SCE_MAP_HOLDING_DECLARE(prefix, K, V, B, FEED, START)                                                          \
    SCE_MAP_HOLDING_ORDERED_DECLARE(prefix, K, V, B, FEED, START, NULL)

/* `SCE_MAP_HOLDING_DECLARE` of a map walked in the order of the comparison `BEFORE` of its
 * keys (docs/adr/0207, D1), as `SCE_MAP_ORDERED_DECLARE` declares a map of other values; the
 * order of each map and set a record holds is its own type's. */
#define SCE_MAP_HOLDING_ORDERED_DECLARE(prefix, K, V, B, FEED, START, BEFORE)                                          \
    SCE_MAP_HOLDING_ORDERED_DECLARE_(prefix, K, V, B, FEED, START, BEFORE, K key, &key)

/* `SCE_MAP_HOLDING_ORDERED_DECLARE` of a key as wide as its bound, taken by a pointer to it,
 * as `SCE_MAP_WIDE_KEY_DECLARE` takes one. */
#define SCE_MAP_HOLDING_WIDE_KEY_DECLARE(prefix, K, V, B, FEED, START, BEFORE)                                         \
    SCE_MAP_HOLDING_ORDERED_DECLARE_(prefix, K, V, B, FEED, START, BEFORE, const K *key, key)

/* What `SCE_MAP_HOLDING_ORDERED_DECLARE` and `SCE_MAP_HOLDING_WIDE_KEY_DECLARE` declare, a key
 * taken as `KEY_PARAM` and reached at `KEY_AT`. */
#define SCE_MAP_HOLDING_ORDERED_DECLARE_(prefix, K, V, B, FEED, START, BEFORE, KEY_PARAM, KEY_AT)                      \
    SCE_MAP_TYPE_(prefix, K, V, B, FEED, BEFORE, KEY_PARAM, KEY_AT)                                                    \
    SCE_MAP_LENT_INIT_(prefix, START(&map->absent, sce_map_seed_of_inner(seed)))                                       \
    /* The empty map, each map of the record a read at an absent key gives started empty under                         \
     * a seed drawn from `seed`. */                                                                                    \
    static inline void prefix##_start(prefix##_t *map, sce_map_seed_t seed) {                                          \
        sce_map_start(map, prefix##_layout(), seed);                                                                   \
        START(&map->absent, sce_map_seed_of_inner(seed));                                                              \
    }                                                                                                                  \
    /* `sce_map_put_entry` of a key of `K`: the record of the key zero but for its maps, each                          \
     * started empty under a seed drawn from the map's, to be written in place, or NULL when the                       \
     * map is full. */                                                                                                 \
    static inline V *prefix##_put_entry(prefix##_t *map, KEY_PARAM, sce_map_put_outcome_t *outcome) {                  \
        V *value = (V *)sce_map_put_entry(map, KEY_AT, sizeof(K), outcome);                                            \
        if (value != NULL) {                                                                                           \
            START(value, sce_map_seed_of_inner(map->core.seed));                                                       \
        }                                                                                                              \
        return value;                                                                                                  \
    }                                                                                                                  \
    /* `prefix##_put_entry` of the lent map of this type. */                                                           \
    static inline V *prefix##_lent_put_entry(prefix##_lent_t *map, KEY_PARAM, sce_map_put_outcome_t *outcome) {        \
        V *value = (V *)sce_map_put_entry(map, KEY_AT, sizeof(K), outcome);                                            \
        if (value != NULL) {                                                                                           \
            START(value, sce_map_seed_of_inner(map->core.seed));                                                       \
        }                                                                                                              \
        return value;                                                                                                  \
    }                                                                                                                  \
    /* `sce_map_assign` of a map of this type: each record taken whole, with the maps it holds. */                     \
    static inline void prefix##_assign(prefix##_t *to, const prefix##_t *from) {                                       \
        sce_map_assign(to, from);                                                                                      \
    }

/* The type `prefix##_t` of a set of at most `B` keys of `K`, the map whose entries carry no
 * value, declared as `SCE_MAP_DECLARE` declares a map, and the lent set of the same key and
 * bound, `prefix##_lent_t` (docs/adr/0154), made and put as the lent map is. */
#define SCE_SET_DECLARE(prefix, K, B, FEED) SCE_SET_ORDERED_DECLARE(prefix, K, B, FEED, NULL)

/* `SCE_SET_DECLARE` of a set walked in the order of the comparison `BEFORE` of its keys
 * (docs/adr/0207, D1), as `SCE_MAP_ORDERED_DECLARE` declares a map. */
#define SCE_SET_ORDERED_DECLARE(prefix, K, B, FEED, BEFORE)                                                            \
    SCE_SET_ORDERED_DECLARE_(prefix, K, B, FEED, BEFORE, K key, &key)

/* `SCE_SET_ORDERED_DECLARE` of a key as wide as its bound, taken by a pointer to it, as
 * `SCE_MAP_WIDE_KEY_DECLARE` takes one. */
#define SCE_SET_WIDE_KEY_DECLARE(prefix, K, B, FEED, BEFORE)                                                           \
    SCE_SET_ORDERED_DECLARE_(prefix, K, B, FEED, BEFORE, const K *key, key)

/* What `SCE_SET_ORDERED_DECLARE` and `SCE_SET_WIDE_KEY_DECLARE` declare, a key taken as
 * `KEY_PARAM` and reached at `KEY_AT`. */
#define SCE_SET_ORDERED_DECLARE_(prefix, K, B, FEED, BEFORE, KEY_PARAM, KEY_AT)                                        \
    SCE_STATIC_ASSERT((B) >= 1u && (B) <= 0x7fffffffu, "a set's bound is at least 1 and twice it 32 bits");            \
    typedef struct {                                                                                                   \
        sce_map_links_t links;                                                                                         \
        K key;                                                                                                         \
    } prefix##_slot_t;                                                                                                 \
    typedef struct {                                                                                                   \
        sce_map_core_t core;                                                                                           \
        uint32_t index[2u * (B)];                                                                                      \
        prefix##_slot_t slots[B];                                                                                      \
    } prefix##_t;                                                                                                      \
    typedef struct {                                                                                                   \
        sce_map_links_t links;                                                                                         \
        uint64_t generation;                                                                                           \
        K key;                                                                                                         \
    } prefix##_lent_slot_t;                                                                                            \
    typedef struct {                                                                                                   \
        sce_map_core_t core;                                                                                           \
        sce_map_runs_t runs;                                                                                           \
    } prefix##_lent_t;                                                                                                 \
    /* What a host reads, as a map's view is read. */                                                                  \
    typedef struct {                                                                                                   \
        const prefix##_slot_t *entries;                                                                                \
        uint32_t first;                                                                                                \
        size_t len;                                                                                                    \
    } prefix##_view_t;                                                                                                 \
    static inline const sce_map_layout_t *prefix##_layout(void) {                                                      \
        static const sce_map_layout_t layout = {(uint32_t)(B),                                                         \
                                                sizeof(prefix##_slot_t),                                               \
                                                offsetof(prefix##_slot_t, key),                                        \
                                                sizeof(K),                                                             \
                                                0u,                                                                    \
                                                0u,                                                                    \
                                                offsetof(prefix##_t, index),                                           \
                                                offsetof(prefix##_t, slots),                                           \
                                                0u,                                                                    \
                                                FEED,                                                                  \
                                                SCE_MAP_OWNED,                                                         \
                                                0u,                                                                    \
                                                0u,                                                                    \
                                                prefix##_layout,                                                       \
                                                BEFORE};                                                               \
        return &layout;                                                                                                \
    }                                                                                                                  \
    SCE_MAP_LENT_LAYOUT_(prefix##_lent_layout, prefix, B, SCE_MAP_LENT, sizeof(K), 0u, 0u, 0u, FEED, BEFORE)           \
    SCE_MAP_LENT_LAYOUT_(prefix##_lent_indexed_layout, prefix, B, SCE_MAP_LENT_INDEXED, sizeof(K), 0u, 0u, 0u, FEED,   \
                         BEFORE)                                                                                       \
    SCE_MAP_LENT_INIT_(prefix, (void)0)                                                                                \
    static inline void prefix##_start(prefix##_t *map, sce_map_seed_t seed) {                                          \
        sce_map_start(map, prefix##_layout(), seed);                                                                   \
    }                                                                                                                  \
    /* `sce_map_assign` of a set of this type: what a map of sets of this type takes a value by. */                    \
    static inline void prefix##_assign(prefix##_t *to, const prefix##_t *from) {                                       \
        sce_map_assign(to, from);                                                                                      \
    }                                                                                                                  \
    static inline sce_map_put_outcome_t prefix##_put(prefix##_t *map, KEY_PARAM) {                                     \
        return sce_map_put(map, KEY_AT, sizeof(K), NULL, 0u);                                                          \
    }                                                                                                                  \
    static inline sce_map_remove_outcome_t prefix##_remove(prefix##_t *map, KEY_PARAM) {                               \
        return sce_map_remove(map, KEY_AT, NULL);                                                                      \
    }                                                                                                                  \
    static inline sce_map_put_outcome_t prefix##_lent_put(prefix##_lent_t *map, KEY_PARAM) {                           \
        return sce_map_put(map, KEY_AT, sizeof(K), NULL, 0u);                                                          \
    }                                                                                                                  \
    /* `sce_map_put_slot` of a key of `K`. */                                                                          \
    static inline sce_map_put_outcome_t prefix##_lent_put_slot(prefix##_lent_t *map, KEY_PARAM,                        \
                                                               sce_map_slot_t *slot) {                                 \
        return sce_map_put_slot(map, KEY_AT, sizeof(K), NULL, 0u, slot);                                               \
    }                                                                                                                  \
    static inline sce_map_remove_outcome_t prefix##_lent_remove(prefix##_lent_t *map, KEY_PARAM) {                     \
        return sce_map_remove(map, KEY_AT, NULL);                                                                      \
    }                                                                                                                  \
    static inline prefix##_view_t prefix##_view(const prefix##_t *map) {                                               \
        prefix##_view_t view;                                                                                          \
        view.entries = map->slots;                                                                                     \
        view.first = map->core.head;                                                                                   \
        view.len = map->core.live;                                                                                     \
        return view;                                                                                                   \
    }

#ifdef __cplusplus
}
#endif

#endif /* SCE_C_FORGE_MAP_H */
