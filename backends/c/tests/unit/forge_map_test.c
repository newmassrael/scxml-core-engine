// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A map and a set (docs/adr/0108, D1 to D8) as a `sce-static` machine generated as C holds
// them (`sce/c/forge/map.h`): entry slots with a free list, a doubly linked order through
// them, and an open-addressing index of twice the bound, hashed by SipHash-1-3 under a seed
// each map is started with. The checks are the Rust runtime's
// (`backends/rust/portable-bytes/src/map.rs`), held of the C one: SipHash meets the
// reference vectors, keys are equal by their canonical bytes, a record key is its fields in
// order, a map keeps the order its keys were first put and answers `full` unchanged, a
// remove moves no entry, the order survives a long sequence of puts, removes and clears
// against a list of the entries in order, keys chosen to collide under one seed spread
// under another, and a rebuild of the tombstones keeps every lookup right. A map whose host
// lends its slots (docs/adr/0154), with and without an index, answers what the map that holds
// its own arrays answers, takes no more than its limit, names each entry by a slot that a
// remove or a clear makes stale, and retires a slot whose generation would wrap. A map whose
// type names the order it is walked in (docs/adr/0207) is walked in the order of its
// comparison in every storage, keeps the sorted positions of its entries beside their links,
// calls the comparison for a put of an absent key and for nothing else, and holds the same
// entries as a map of the put order whatever the comparison answers. A search made once
// (docs/adr/0161), read and put through, answers what a search made each time answers, in
// every storage.
//
// Each check names what it holds; the line that breaks it is the one in the header that
// spells what the check names.

#include <sce/c/forge/map.h>

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

// The buffers a machine declares for a text of one bound, as the generator writes them.
typedef struct {
    char data[4 + 1];
} sce_static_string_4_t;

typedef struct {
    char data[8 + 1];
} sce_static_string_8_t;

static sce_static_string_4_t word4(const char *text) {
    sce_static_string_4_t value;
    memset(&value, 0, sizeof(value));
    (void)strncpy(value.data, text, 4u);
    return value;
}

static sce_static_string_8_t word8(const char *text) {
    sce_static_string_8_t value;
    memset(&value, 0, sizeof(value));
    (void)strncpy(value.data, text, 8u);
    return value;
}

// A record of two keys, written field by field, as a generated record key is.
typedef struct {
    uint64_t low;
    uint64_t high;
} pair_t;

static void pair_map_key(const void *key, sce_map_sink_t *sink) {
    const pair_t *pair = (const pair_t *)key;
    sce_map_feed_uint(sink, pair->low);
    sce_map_feed_uint(sink, pair->high);
}

SCE_MAP_DECLARE(small_map, uint8_t, uint8_t, 3u, sce_map_key_uint8)
SCE_MAP_DECLARE(slots_map, uint16_t, uint16_t, 8u, sce_map_key_uint16)
SCE_MAP_DECLARE(order_map, uint16_t, uint32_t, 12u, sce_map_key_uint16)
SCE_MAP_DECLARE(spread_map, uint32_t, uint32_t, 16u, sce_map_key_uint32)
SCE_MAP_DECLARE(churn_map, uint32_t, uint32_t, 6u, sce_map_key_uint32)
SCE_MAP_DECLARE(pair_map, pair_t, uint32_t, 4u, pair_map_key)
SCE_MAP_DECLARE(amount_map, uint32_t, int32_t, 3u, sce_map_key_uint32)
SCE_MAP_DECLARE(narrow_map, sce_static_string_4_t, uint8_t, 2u, sce_map_key_text)
SCE_MAP_DECLARE(wide_map, sce_static_string_8_t, uint8_t, 4u, sce_map_key_text)
SCE_SET_DECLARE(tag_set, sce_static_string_8_t, 3u, sce_map_key_text)
// docs/adr/0108, D12: a map of maps two deep (a region's table keyed again by a face), and a
// map of sets.
SCE_MAP_DECLARE(face_map, uint32_t, uint32_t, 3u, sce_map_key_uint32)
SCE_MAP_NESTED_DECLARE(region_map, uint16_t, face_map, 2u, sce_map_key_uint16)
SCE_MAP_NESTED_DECLARE(world_map, uint8_t, region_map, 2u, sce_map_key_uint8)
SCE_SET_DECLARE(peer_set, uint32_t, 2u, sce_map_key_uint32)
SCE_MAP_NESTED_DECLARE(peers_map, uint16_t, peer_set, 2u, sce_map_key_uint16)

// docs/adr/0108, D13 item 2: a map whose value is a record that holds a map and a set, each
// started where the record stands under a seed of its own.
typedef struct {
    uint32_t id;
    face_map_t faces;
    peer_set_t peers;
} hat_t;

static void hat_start_maps(hat_t *value, sce_map_seed_t seed) {
    face_map_start(&value->faces, sce_map_seed_derive(seed, 1u));
    peer_set_start(&value->peers, sce_map_seed_derive(seed, 2u));
}

SCE_MAP_HOLDING_DECLARE(hat_map, uint16_t, hat_t, 2u, sce_map_key_uint16, hat_start_maps)

// docs/adr/0207, D2: the comparisons the ordered maps below name, each handed two keys as the
// map holds them. Every call is counted, so a check can hold which operations call one.
static unsigned before_calls = 0u;

static bool uint8_ascending(const void *a, const void *b) {
    ++before_calls;
    return *(const uint8_t *)a < *(const uint8_t *)b;
}

static bool uint16_descending(const void *a, const void *b) {
    ++before_calls;
    return *(const uint16_t *)a > *(const uint16_t *)b;
}

static bool text_ascending(const void *a, const void *b) {
    ++before_calls;
    return strcmp(((const sce_static_string_8_t *)a)->data, ((const sce_static_string_8_t *)b)->data) < 0;
}

// No order: neither irreflexive nor transitive, and two keys may each be before the other.
static bool uint16_unruly(const void *a, const void *b) {
    ++before_calls;
    return ((unsigned)*(const uint16_t *)a * 7u + (unsigned)*(const uint16_t *)b * 3u) % 5u < 3u;
}

SCE_MAP_ORDERED_DECLARE(sorted_small_map, uint8_t, uint8_t, 3u, sce_map_key_uint8, uint8_ascending)
SCE_MAP_ORDERED_DECLARE(sorted_map, uint16_t, uint32_t, 12u, sce_map_key_uint16, uint16_descending)
SCE_MAP_ORDERED_DECLARE(sorted_wide_map, uint16_t, uint32_t, 16u, sce_map_key_uint16, uint16_descending)
SCE_MAP_ORDERED_DECLARE(unruly_map, uint16_t, uint32_t, 12u, sce_map_key_uint16, uint16_unruly)
SCE_SET_ORDERED_DECLARE(sorted_tag_set, sce_static_string_8_t, 3u, sce_map_key_text, text_ascending)
SCE_SET_ORDERED_DECLARE(sorted_peer_set, uint16_t, 4u, sce_map_key_uint16, uint16_descending)
SCE_MAP_NESTED_ORDERED_DECLARE(sorted_peers_map, uint8_t, sorted_peer_set, 3u, sce_map_key_uint8, uint8_ascending)
SCE_MAP_HOLDING_ORDERED_DECLARE(sorted_hat_map, uint16_t, hat_t, 3u, sce_map_key_uint16, hat_start_maps,
                                uint16_descending)

// docs/adr/0175, D11: the types of keys as wide as their bounds, whose functions take a pointer
// to the key, in each shape a map is declared in.
SCE_MAP_WIDE_KEY_DECLARE(lent_key_map, sce_static_string_8_t, uint8_t, 4u, sce_map_key_text, NULL)
SCE_SET_WIDE_KEY_DECLARE(lent_key_set, sce_static_string_8_t, 3u, sce_map_key_text, text_ascending)
SCE_MAP_NESTED_WIDE_KEY_DECLARE(lent_key_peers_map, pair_t, peer_set, 2u, pair_map_key, NULL)
SCE_MAP_HOLDING_WIDE_KEY_DECLARE(lent_key_hat_map, pair_t, hat_t, 2u, pair_map_key, hat_start_maps, NULL)

static int failures = 0;

static void expect(bool holds, const char *what) {
    if (!holds) {
        (void)fprintf(stderr, "FAIL: %s\n", what);
        failures++;
    }
}

static const sce_map_seed_t SEED = {UINT64_C(0x0123456789abcdef), UINT64_C(0xfedcba9876543210)};
static const sce_map_seed_t OTHER_SEED = {UINT64_C(0x0f1e2d3c4b5a6978), UINT64_C(0x8796a5b4c3d2e1f0)};

static uint64_t sip24(sce_map_seed_t key, const uint8_t *message, size_t len) {
    sce_siphash_t sip;
    sce_siphash_begin(&sip, key, 2u, 4u);
    sce_siphash_write(&sip, message, len);
    return sce_siphash_finish(&sip);
}

// The one implementation of the rounds, held to the SipHash-2-4 vectors of the reference: the
// paper's own (Appendix A, a message of the bytes 0 to 14) and the empty message of its
// reference implementation's table, both under the key of the bytes 0 to 15. SipHash-1-3 is
// the same code with other round counts.
static void siphash_meets_the_reference_vectors(void) {
    uint8_t key_bytes[16];
    uint8_t message[15];
    for (unsigned i = 0u; i < 16u; ++i) {
        key_bytes[i] = (uint8_t)i;
    }
    for (unsigned i = 0u; i < 15u; ++i) {
        message[i] = (uint8_t)i;
    }
    const sce_map_seed_t key = sce_map_seed_of_bytes(key_bytes);
    expect(sip24(key, message, 0u) == UINT64_C(0x726fdb47dd0e0e31), "SipHash-2-4 of the empty message");
    expect(sip24(key, message, sizeof(message)) == UINT64_C(0xa129ca6149be45e5), "SipHash-2-4 of the paper's message");
    // A message written in pieces hashes as the same message written whole.
    sce_siphash_t pieces;
    sce_siphash_begin(&pieces, key, 2u, 4u);
    sce_siphash_write(&pieces, message, 3u);
    sce_siphash_write(&pieces, message + 3, 8u);
    sce_siphash_write(&pieces, message + 11, 4u);
    expect(sce_siphash_finish(&pieces) == UINT64_C(0xa129ca6149be45e5), "a message written in pieces");
    // SipHash-1-3 is another function of the same key and message.
    sce_siphash_t sip13;
    sce_siphash_begin(&sip13, key, 1u, 3u);
    sce_siphash_write(&sip13, message, sizeof(message));
    expect(sce_siphash_finish(&sip13) != UINT64_C(0xa129ca6149be45e5), "SipHash-1-3 is not SipHash-2-4");
}

// Two values are one key exactly when they write the same bytes: an integer whatever its
// width, a text whatever holds it, and two texts whose bytes run together alike are not one
// key.
static void keys_are_equal_by_their_canonical_bytes(void) {
    const uint8_t seven8 = 7u;
    const int32_t seven32 = 7;
    const uint64_t seven64 = 7u;
    const uint16_t seven16 = 7u;
    const uint32_t eight = 8u;
    const int32_t minus_one = -1;
    const uint32_t most = UINT32_MAX;
    expect(sce_map_same_key(&seven8, sce_map_key_uint8, &seven32, sce_map_key_int32), "7u8 is 7i32");
    expect(sce_map_same_key(&seven64, sce_map_key_uint64, &seven16, sce_map_key_uint16), "7u64 is 7u16");
    expect(!sce_map_same_key(&seven64, sce_map_key_uint64, &eight, sce_map_key_uint32), "7 is not 8");
    expect(!sce_map_same_key(&minus_one, sce_map_key_int32, &most, sce_map_key_uint32), "-1 is not u32::MAX");
    const sce_static_string_8_t red = word8("red");
    const char *red_text = "red";
    const char *re_text = "re";
    const char *redd_text = "redd";
    expect(sce_map_same_key(&red, sce_map_key_text, &red_text, sce_map_key_text_at), "a buffer and its text");
    expect(!sce_map_same_key(&red, sce_map_key_text, &re_text, sce_map_key_text_at), "red is not re");
    expect(!sce_map_same_key(&red, sce_map_key_text, &redd_text, sce_map_key_text_at), "red is not redd");
    // A byte string is the key of its length and its bytes.
    const uint8_t two[] = {0x00u, 0xffu};
    const uint8_t three[] = {0x00u, 0xffu, 0x00u};
    const sce_forge_bytes_view_t two_view = {two, sizeof(two)};
    const sce_forge_bytes_view_t two_again = {two, sizeof(two)};
    const sce_forge_bytes_view_t three_view = {three, sizeof(three)};
    expect(sce_map_same_key(&two_view, sce_map_key_bytes_view, &two_again, sce_map_key_bytes_view), "two bytes");
    expect(!sce_map_same_key(&two_view, sce_map_key_bytes_view, &three_view, sce_map_key_bytes_view),
           "a trailing zero byte is another key");
    const bool yes = true;
    const bool no = false;
    expect(sce_map_same_key(&yes, sce_map_key_bool, &yes, sce_map_key_bool), "true is true");
    expect(!sce_map_same_key(&yes, sce_map_key_bool, &no, sce_map_key_bool), "true is not false");
    expect(sce_map_hash(SEED, &red, sce_map_key_text) == sce_map_hash(SEED, &red_text, sce_map_key_text_at),
           "a buffer and its text hash alike");
    expect(sce_map_hash(SEED, &seven8, sce_map_key_uint8) == sce_map_hash(SEED, &seven64, sce_map_key_uint64),
           "7u8 and 7u64 hash alike");
    // The probes a read makes hold the canonical bytes of the value they are made of.
    expect(sce_map_same_key(&seven16, sce_map_key_uint16, SCE_MAP_KEY_UINT(7), sce_map_key_uint64),
           "the unsigned probe of 7");
    expect(sce_map_same_key(&minus_one, sce_map_key_int32, SCE_MAP_KEY_INT(-1), sce_map_key_int64),
           "the signed probe of -1");
    expect(sce_map_same_key(&red, sce_map_key_text, SCE_MAP_KEY_TEXT("red"), sce_map_key_text_at),
           "the probe of a text");
    expect(sce_map_same_key(&two_view, sce_map_key_bytes_view, SCE_MAP_KEY_BYTES(two_again), sce_map_key_bytes_view),
           "the probe of a byte string");
}

// A record key is its fields in order: the halves swapped are another key.
static void a_record_key_is_its_fields_in_order(void) {
    static pair_map_t seen;
    pair_map_start(&seen, SEED);
    const pair_t one = {1u, 0u};
    const pair_t swapped = {0u, 1u};
    const pair_t eleven_one = {11u, 1u};
    const pair_t one_eleven = {1u, 11u};
    expect(pair_map_put(&seen, one, 1u) == SCE_MAP_PUT_INSERTED, "the first pair is inserted");
    expect(pair_map_put(&seen, swapped, 1u) == SCE_MAP_PUT_INSERTED, "the swapped pair is another key");
    expect(pair_map_put(&seen, eleven_one, 1u) == SCE_MAP_PUT_INSERTED, "11 and 1 are inserted");
    expect(pair_map_put(&seen, one_eleven, 1u) == SCE_MAP_PUT_INSERTED, "1 and 11 are another key");
    expect(pair_map_put(&seen, one, 2u) == SCE_MAP_PUT_REPLACED, "the first pair again is replaced");
    const sce_map_found_t found = sce_map_lookup(&seen, &one, NULL);
    expect(found.found && *(const uint32_t *)found.value == 2u, "the first pair holds its new value");
    const sce_map_found_t other = sce_map_lookup(&seen, &swapped, NULL);
    expect(other.found && *(const uint32_t *)other.value == 1u, "the swapped pair holds its own");
    expect(sce_map_count(&seen) == 4u, "four pairs are held");
}

// The entries of a `small_map_t` or a `small_map_lent_t` in order, written into `keys` and
// `values`: how many.
static size_t small_entries(const void *map, uint8_t *keys, uint8_t *values) {
    size_t n = 0u;
    for (uint32_t at = sce_map_first(map); at != SCE_MAP_NO_ENTRY; at = sce_map_next(map, at)) {
        keys[n] = *(const uint8_t *)sce_map_key_at(map, at);
        values[n] = *(const uint8_t *)sce_map_value_at(map, at);
        ++n;
    }
    return n;
}

// docs/adr/0108, D2 and D4: a put of a key that is present replaces its value where it
// stands, a removed key put again goes last, a full map answers `full` and is as it was, and
// a key it holds is replaced however full it is.
static void a_map_keeps_the_order_its_keys_were_first_put(void) {
    static small_map_t map;
    static small_map_t before;
    uint8_t keys[3];
    uint8_t values[3];
    small_map_start(&map, SEED);
    expect(small_map_put(&map, 1u, 10u) == SCE_MAP_PUT_INSERTED, "1 is inserted");
    expect(small_map_put(&map, 2u, 20u) == SCE_MAP_PUT_INSERTED, "2 is inserted");
    expect(small_map_put(&map, 3u, 30u) == SCE_MAP_PUT_INSERTED, "3 is inserted");
    expect(small_map_put(&map, 1u, 11u) == SCE_MAP_PUT_REPLACED, "1 again is replaced");
    expect(small_entries(&map, keys, values) == 3u && keys[0] == 1u && values[0] == 11u && keys[1] == 2u &&
               values[1] == 20u && keys[2] == 3u && values[2] == 30u,
           "a replaced key keeps its place");
    memcpy(&before, &map, sizeof(map));
    expect(small_map_put(&map, 4u, 40u) == SCE_MAP_PUT_FULL, "a fourth key is full");
    expect(memcmp(&map, &before, sizeof(map)) == 0, "a full map is as it was");
    expect(small_map_put(&map, 2u, 21u) == SCE_MAP_PUT_REPLACED, "a full map replaces a key it holds");
    expect(small_map_remove(&map, 1u) == SCE_MAP_REMOVE_REMOVED, "1 is removed");
    expect(small_map_remove(&map, 1u) == SCE_MAP_REMOVE_ABSENT, "1 again is absent");
    expect(small_map_put(&map, 1u, 12u) == SCE_MAP_PUT_INSERTED, "1 is inserted again");
    expect(small_entries(&map, keys, values) == 3u && keys[0] == 2u && values[0] == 21u && keys[1] == 3u &&
               values[1] == 30u && keys[2] == 1u && values[2] == 12u,
           "a removed key put again goes last");
    sce_map_clear(&map);
    expect(sce_map_count(&map) == 0u && sce_map_first(&map) == SCE_MAP_NO_ENTRY, "a cleared map is empty");
    expect(small_map_put(&map, 5u, 50u) == SCE_MAP_PUT_INSERTED, "a cleared map takes a key");
    expect(small_entries(&map, keys, values) == 1u && keys[0] == 5u && values[0] == 50u, "it holds that key alone");
}

// The position of `key` in `map`, walked in its order, or no entry.
static uint32_t slot_of(const slots_map_t *map, uint16_t key) {
    for (uint32_t at = sce_map_first(map); at != SCE_MAP_NO_ENTRY; at = sce_map_next(map, at)) {
        if (*(const uint16_t *)sce_map_key_at(map, at) == key) {
            return at;
        }
    }
    return SCE_MAP_NO_ENTRY;
}

// docs/adr/0108, D8: a remove moves no entry. Each other entry stays in the slot it was put
// in, and a walk by positions meets them in order.
static void a_remove_moves_no_entry(void) {
    static slots_map_t map;
    uint32_t before[8];
    slots_map_start(&map, SEED);
    for (uint16_t key = 0u; key < 8u; ++key) {
        expect(slots_map_put(&map, key, (uint16_t)(key * 10u)) == SCE_MAP_PUT_INSERTED, "a key below 8 is inserted");
    }
    for (uint16_t key = 0u; key < 8u; ++key) {
        before[key] = slot_of(&map, key);
    }
    expect(slots_map_remove(&map, 3u) == SCE_MAP_REMOVE_REMOVED, "3 is removed");
    expect(slots_map_remove(&map, 6u) == SCE_MAP_REMOVE_REMOVED, "6 is removed");
    for (uint16_t key = 0u; key < 8u; ++key) {
        if (key == 3u || key == 6u) {
            continue;
        }
        const uint32_t at = slot_of(&map, key);
        expect(at == before[key], "an entry another remove left stays in its slot");
        expect(at != SCE_MAP_NO_ENTRY && *(const uint16_t *)sce_map_value_at(&map, at) == key * 10u,
               "an entry another remove left keeps its value");
    }
    // The slot a remove gave back is the one the next put takes.
    expect(slots_map_put(&map, 100u, 1u) == SCE_MAP_PUT_INSERTED, "100 is inserted");
    expect(slot_of(&map, 100u) == before[6], "the slot the last remove gave back is taken");
}

// A deterministic source of operations: xorshift64.
static uint64_t xorshift(uint64_t *state) {
    uint64_t x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    return x;
}

// docs/adr/0108, D2 and D8: the order survives any sequence of puts, removes and clears. Many
// operations, drawn over a few keys so each is put, replaced and removed again and again, run
// on a map and on a list of its entries in order; after each the two hold the same entries in
// the same order, and each key the list holds is found and each it does not is not. Over a
// small bound, so the map is full often and its tombstones are rebuilt away often.
static void order_survives_any_sequence_of_puts_removes_and_clears(void) {
    enum { BOUND = 12, KEYS = 24, STEPS = 20000 };

    static order_map_t map;
    uint16_t model_keys[BOUND];
    uint32_t model_values[BOUND];
    size_t model_len = 0u;
    uint64_t source = UINT64_C(0x9e3779b97f4a7c15);
    bool kept = true;
    order_map_start(&map, SEED);
    for (int step = 0; step < STEPS && kept; ++step) {
        const uint64_t draw = xorshift(&source);
        const uint16_t key = (uint16_t)(draw % KEYS);
        const uint32_t value = (uint32_t)(draw >> 32);
        const uint64_t op = (draw >> 8) % 16u;
        size_t at = 0u;
        while (at < model_len && model_keys[at] != key) {
            ++at;
        }
        if (op <= 8u) {
            sce_map_put_outcome_t expected;
            if (at < model_len) {
                model_values[at] = value;
                expected = SCE_MAP_PUT_REPLACED;
            } else if (model_len == BOUND) {
                expected = SCE_MAP_PUT_FULL;
            } else {
                model_keys[model_len] = key;
                model_values[model_len] = value;
                ++model_len;
                expected = SCE_MAP_PUT_INSERTED;
            }
            kept = order_map_put(&map, key, value) == expected;
        } else if (op <= 14u) {
            sce_map_remove_outcome_t expected = SCE_MAP_REMOVE_ABSENT;
            if (at < model_len) {
                for (size_t i = at + 1u; i < model_len; ++i) {
                    model_keys[i - 1u] = model_keys[i];
                    model_values[i - 1u] = model_values[i];
                }
                --model_len;
                expected = SCE_MAP_REMOVE_REMOVED;
            }
            kept = order_map_remove(&map, key) == expected;
        } else {
            model_len = 0u;
            sce_map_clear(&map);
        }
        kept = kept && sce_map_count(&map) == model_len;
        size_t walked = 0u;
        for (uint32_t pos = sce_map_first(&map); kept && pos != SCE_MAP_NO_ENTRY; pos = sce_map_next(&map, pos)) {
            kept = walked < model_len && *(const uint16_t *)sce_map_key_at(&map, pos) == model_keys[walked] &&
                   *(const uint32_t *)sce_map_value_at(&map, pos) == model_values[walked];
            ++walked;
        }
        kept = kept && walked == model_len;
        for (uint16_t probe = 0u; kept && probe < KEYS; ++probe) {
            size_t held = 0u;
            while (held < model_len && model_keys[held] != probe) {
                ++held;
            }
            const sce_map_found_t found = sce_map_lookup(&map, &probe, NULL);
            kept = found.found == (held < model_len) &&
                   (!found.found || *(const uint32_t *)found.value == model_values[held]);
        }
        kept = kept && map.core.tombstones <= map.core.live;
        if (!kept) {
            (void)fprintf(stderr, "FAIL: the map and its reference part at step %d\n", step);
            failures++;
        }
    }
}

// The cell of the index of `cells` cells the key `key` starts its probe at, under `seed`.
static size_t home_of(sce_map_seed_t seed, uint32_t key, uint32_t cells) {
    return sce_map_home(sce_map_hash(seed, &key, sce_map_key_uint32), cells);
}

// docs/adr/0108, D8: the hash is keyed. Keys chosen so that all of them start their probe at
// one cell under one seed are found all the same, and under another seed they start at many
// cells: a peer that does not know a map's seed cannot choose keys that make every lookup a
// scan.
static void keys_chosen_to_collide_under_one_seed_spread_under_another(void) {
    enum { BOUND = 16, CHOSEN = 8 };

    const uint32_t cells = 2u * BOUND;
    static spread_map_t flooded;
    uint32_t colliding[CHOSEN];
    size_t chosen = 0u;
    for (uint32_t key = 0u; chosen < CHOSEN; ++key) {
        if (home_of(SEED, key, cells) == 0u) {
            colliding[chosen++] = key;
        }
    }
    // Under the seed they were chosen for, one chain, and every key found.
    spread_map_start(&flooded, SEED);
    for (uint32_t i = 0u; i < CHOSEN; ++i) {
        expect(spread_map_put(&flooded, colliding[i], i) == SCE_MAP_PUT_INSERTED, "a colliding key is inserted");
    }
    for (uint32_t i = 0u; i < CHOSEN; ++i) {
        const sce_map_found_t found = sce_map_lookup(&flooded, &colliding[i], NULL);
        expect(found.found && *(const uint32_t *)found.value == i, "a colliding key is found");
    }
    // Under another seed, they spread.
    size_t distinct = 0u;
    for (size_t i = 0u; i < CHOSEN; ++i) {
        bool seen_before = false;
        for (size_t j = 0u; j < i; ++j) {
            seen_before =
                seen_before || home_of(OTHER_SEED, colliding[j], cells) == home_of(OTHER_SEED, colliding[i], cells);
        }
        if (!seen_before) {
            ++distinct;
        }
    }
    expect(distinct >= 3u, "keys that collide under one seed start at three cells or more under another");
}

// docs/adr/0108, D8: a rebuild of the index keeps every lookup right. Filling and emptying the
// map again and again leaves tombstones that a rebuild clears once they outnumber the live
// entries; each key is found where it is held, under the seed, after every such rebuild.
static void a_rebuild_of_the_tombstones_keeps_every_lookup_right(void) {
    enum { BOUND = 6 };

    static churn_map_t map;
    churn_map_start(&map, OTHER_SEED);
    for (uint32_t round = 0u; round < 50u; ++round) {
        for (uint32_t key = 0u; key < BOUND; ++key) {
            expect(churn_map_put(&map, round * 100u + key, key) == SCE_MAP_PUT_INSERTED, "a round's key is inserted");
        }
        for (uint32_t key = 0u; key + 1u < BOUND; ++key) {
            expect(churn_map_remove(&map, round * 100u + key) == SCE_MAP_REMOVE_REMOVED, "a round's key is removed");
            expect(map.core.tombstones <= map.core.live, "the tombstones never outnumber the entries");
            for (uint32_t later = key + 1u; later < BOUND; ++later) {
                const uint32_t probe = round * 100u + later;
                const sce_map_found_t found = sce_map_lookup(&map, &probe, NULL);
                expect(found.found && *(const uint32_t *)found.value == later, "a later key is found");
            }
        }
        expect(churn_map_remove(&map, round * 100u + BOUND - 1u) == SCE_MAP_REMOVE_REMOVED, "the last key is removed");
        expect(sce_map_count(&map) == 0u, "the round leaves the map empty");
    }
}

// A set is the map whose entries carry no value: a key it holds is replaced and stays where
// it was, one past the bound is full, and a text set is probed by a text.
static void a_set_holds_keys_in_the_order_they_were_first_put(void) {
    static tag_set_t tags;
    const char *walked[3];
    size_t n = 0u;
    tag_set_start(&tags, SEED);
    expect(tag_set_put(&tags, word8("red")) == SCE_MAP_PUT_INSERTED, "red is inserted");
    expect(tag_set_put(&tags, word8("blue")) == SCE_MAP_PUT_INSERTED, "blue is inserted");
    expect(tag_set_put(&tags, word8("red")) == SCE_MAP_PUT_REPLACED, "red again is replaced");
    expect(sce_map_holds(&tags, SCE_MAP_KEY_TEXT("red"), sce_map_key_text_at), "the set holds red");
    expect(sce_map_count(&tags) == 2u, "the set holds two");
    expect(tag_set_remove(&tags, word8("red")) == SCE_MAP_REMOVE_REMOVED, "red is removed");
    expect(tag_set_put(&tags, word8("red")) == SCE_MAP_PUT_INSERTED, "red is inserted again");
    expect(tag_set_put(&tags, word8("green")) == SCE_MAP_PUT_INSERTED, "green is inserted");
    expect(tag_set_put(&tags, word8("pink")) == SCE_MAP_PUT_FULL, "pink is full");
    for (uint32_t at = sce_map_first(&tags); at != SCE_MAP_NO_ENTRY && n < 3u; at = sce_map_next(&tags, at)) {
        walked[n++] = ((const sce_static_string_8_t *)sce_map_key_at(&tags, at))->data;
    }
    expect(n == 3u && strcmp(walked[0], "blue") == 0 && strcmp(walked[1], "red") == 0 &&
               strcmp(walked[2], "green") == 0,
           "the set walks blue, red, green");
    // A host's view walks the same order through the entries' links.
    const tag_set_view_t view = tag_set_view(&tags);
    expect(view.len == 3u && view.first != SCE_MAP_NO_ENTRY &&
               strcmp(view.entries[view.first - 1u].key.data, "blue") == 0,
           "the view begins at blue");
}

// The reads an expression lowers to: `len`, `has`, `m[k]` and a read that finds nothing,
// which fails `out-of-range` and gives the zero value.
static void the_reads_of_an_expression_answer_what_the_map_holds(void) {
    static amount_map_t amounts;
    sce_forge_algorithm_failure_t failure = {0};
    amount_map_start(&amounts, SEED);
    expect(sce_map_count(&amounts) == 0u, "an empty map holds none");
    expect(!sce_map_holds(&amounts, SCE_MAP_KEY_UINT(7), sce_map_key_uint64), "an empty map holds no 7");
    const int32_t absent = SCE_MAP_VALUE_OF(
        amounts, sce_map_lookup_take(&failure, sce_map_lookup(&amounts, SCE_MAP_KEY_UINT(7), sce_map_key_uint64)));
    expect(failure.failed && failure.error == SCE_FORGE_ALGORITHM_OUT_OF_RANGE && absent == 0,
           "a read of an absent key fails out-of-range and gives zero");
    expect(amount_map_put(&amounts, 7u, 5) == SCE_MAP_PUT_INSERTED, "7 is inserted");
    expect(sce_map_count(&amounts) == 1u, "the map holds one");
    expect(sce_map_holds(&amounts, SCE_MAP_KEY_UINT(7), sce_map_key_uint64), "the map holds 7");
    expect(sce_map_holds(&amounts, SCE_MAP_KEY_INT(7), sce_map_key_int64), "the map holds a signed 7");
    sce_forge_algorithm_failure_t none = {0};
    const int32_t five = SCE_MAP_VALUE_OF(
        amounts, sce_map_lookup_take(&none, sce_map_lookup(&amounts, SCE_MAP_KEY_UINT(7), sce_map_key_uint64)));
    expect(!none.failed && five == 5, "the value at 7 is 5");
}

// docs/adr/0108, D2: a map taken whole into a place of a larger bound, its texts into larger
// bounds, holds the same entries in the same order under its own seed; one taken into itself
// is as it was.
static void a_map_assigned_into_a_larger_bound_keeps_its_entries_in_order(void) {
    static narrow_map_t small;
    static wide_map_t wide;
    narrow_map_start(&small, SEED);
    wide_map_start(&wide, OTHER_SEED);
    expect(narrow_map_put(&small, word4("b"), 2u) == SCE_MAP_PUT_INSERTED, "b is inserted");
    expect(narrow_map_put(&small, word4("a"), 1u) == SCE_MAP_PUT_INSERTED, "a is inserted");
    expect(wide_map_put(&wide, word8("stale"), 9u) == SCE_MAP_PUT_INSERTED, "the place holds an entry before");
    sce_map_assign(&wide, &small);
    const uint32_t first = sce_map_first(&wide);
    const uint32_t second = sce_map_next(&wide, first);
    expect(sce_map_count(&wide) == 2u && first != SCE_MAP_NO_ENTRY && second != SCE_MAP_NO_ENTRY,
           "the place holds the two entries");
    expect(strcmp(((const sce_static_string_8_t *)sce_map_key_at(&wide, first))->data, "b") == 0 &&
               *(const uint8_t *)sce_map_value_at(&wide, first) == 2u,
           "b comes first");
    expect(strcmp(((const sce_static_string_8_t *)sce_map_key_at(&wide, second))->data, "a") == 0 &&
               *(const uint8_t *)sce_map_value_at(&wide, second) == 1u,
           "a comes second");
    expect(sce_map_holds(&wide, SCE_MAP_KEY_TEXT("a"), sce_map_key_text_at), "the place finds a under its own seed");
    expect(!sce_map_holds(&wide, SCE_MAP_KEY_TEXT("stale"), sce_map_key_text_at), "what the place held is gone");
    sce_map_assign(&small, &small);
    expect(sce_map_count(&small) == 2u, "a map taken into itself is as it was");
}

// A walk of a copy meets the entries of the map as it was, whatever the map is written after.
static void a_copy_for_a_walk_holds_the_map_as_it_was(void) {
    static small_map_t map;
    static small_map_t walked;
    uint8_t keys[3];
    uint8_t values[3];
    small_map_start(&map, SEED);
    expect(small_map_put(&map, 1u, 10u) == SCE_MAP_PUT_INSERTED, "1 is inserted");
    expect(small_map_put(&map, 2u, 20u) == SCE_MAP_PUT_INSERTED, "2 is inserted");
    sce_map_copy_for_walk(&walked, &map);
    expect(small_map_remove(&map, 1u) == SCE_MAP_REMOVE_REMOVED, "1 is removed from the map");
    expect(small_entries(&walked, keys, values) == 2u && keys[0] == 1u && keys[1] == 2u, "the copy walks both entries");
}

// The seeds of one machine's maps are drawn apart from one another and from the seed they are
// drawn from.
static void the_seeds_of_a_machine_s_maps_are_drawn_apart(void) {
    const sce_map_seed_t first = sce_map_seed_derive(SEED, 0u);
    const sce_map_seed_t second = sce_map_seed_derive(SEED, 1u);
    const sce_map_seed_t again = sce_map_seed_derive(SEED, 0u);
    expect(first.k0 != second.k0 || first.k1 != second.k1, "two ordinals draw two seeds");
    expect(first.k0 != SEED.k0 || first.k1 != SEED.k1, "a drawn seed is not the seed it is drawn from");
    expect(first.k0 == again.k0 && first.k1 == again.k1, "one ordinal draws one seed");
    // A child's seed is drawn apart from the parent's own maps' and from another child's.
    const sce_map_seed_t child = sce_map_seed_of_child(SEED, "faces");
    const sce_map_seed_t sibling = sce_map_seed_of_child(SEED, "peers");
    const sce_map_seed_t child_again = sce_map_seed_of_child(SEED, "faces");
    expect(child.k0 != first.k0 || child.k1 != first.k1, "a child's seed is not the parent's first map's");
    expect(child.k0 != sibling.k0 || child.k1 != sibling.k1, "two invokes draw two seeds");
    expect(child.k0 == child_again.k0 && child.k1 == child_again.k1, "one invoke draws one seed");
    expect(child.k0 != SEED.k0 || child.k1 != SEED.k1, "a child's seed is not its parent's");
}

static bool same_seed(sce_map_seed_t a, sce_map_seed_t b) {
    return a.k0 == b.k0 && a.k1 == b.k1;
}

// docs/adr/0108, D12 item 2: a value written through `sce_map_value_mut` changes where it
// stands. The index, the order and the free list are as they were, a key the map does not
// hold answers NULL, and a probe of another width finds the key.
static void a_value_written_in_place_keeps_the_order_and_the_index(void) {
    static small_map_t map;
    static small_map_t before;
    uint8_t keys[3];
    uint8_t values[3];
    small_map_start(&map, SEED);
    expect(small_map_put(&map, 1u, 10u) == SCE_MAP_PUT_INSERTED, "1 is inserted");
    expect(small_map_put(&map, 2u, 20u) == SCE_MAP_PUT_INSERTED, "2 is inserted");
    expect(small_map_put(&map, 3u, 30u) == SCE_MAP_PUT_INSERTED, "3 is inserted");
    expect(small_map_remove(&map, 3u) == SCE_MAP_REMOVE_REMOVED, "3 is removed, its slot on the free list");
    memcpy(&before, &map, sizeof(map));
    const uint8_t two = 2u;
    uint8_t *held = small_map_value_mut(&map, &two, NULL);
    expect(held != NULL && *held == 20u, "the value of 2 is found to be written");
    if (held != NULL) {
        *held = 21u;
    }
    uint8_t *again = small_map_value_mut(&map, SCE_MAP_KEY_UINT(2), sce_map_key_uint64);
    expect(again == held, "a probe of another width finds the same value");
    expect(small_map_value_mut(&map, SCE_MAP_KEY_UINT(3), sce_map_key_uint64) == NULL, "a removed key answers NULL");
    expect(small_map_value_mut(&map, SCE_MAP_KEY_UINT(9), sce_map_key_uint64) == NULL, "an absent key answers NULL");
    expect(memcmp(&map.core, &before.core, sizeof(map.core)) == 0, "the order, the free list and the counts stay");
    expect(memcmp(map.index, before.index, sizeof(map.index)) == 0, "the index stays");
    expect(small_entries(&map, keys, values) == 2u && keys[0] == 1u && values[0] == 10u && keys[1] == 2u &&
               values[1] == 21u,
           "the written value is held where its key stands");
}

// docs/adr/0108, D2 and D12 item 4: `sce_map_put_entry` puts a key with the empty value and
// answers where it is held. An absent key goes last, a present key keeps its place and its
// value is made empty, and a full map answers `full`, NULL and is as it was.
static void an_entry_put_in_place_answers_what_a_put_answers(void) {
    static small_map_t map;
    static small_map_t before;
    uint8_t keys[3];
    uint8_t values[3];
    sce_map_put_outcome_t outcome = SCE_MAP_PUT_FULL;
    small_map_start(&map, SEED);
    expect(small_map_put(&map, 1u, 10u) == SCE_MAP_PUT_INSERTED, "1 is inserted");
    uint8_t *fresh = small_map_put_entry(&map, 2u, &outcome);
    expect(fresh != NULL && outcome == SCE_MAP_PUT_INSERTED && *fresh == 0u, "a new key holds the zero value");
    if (fresh != NULL) {
        *fresh = 20u;
    }
    expect(small_map_put(&map, 3u, 30u) == SCE_MAP_PUT_INSERTED, "3 is inserted");
    outcome = SCE_MAP_PUT_FULL;
    uint8_t *present = small_map_put_entry(&map, 1u, &outcome);
    expect(present != NULL && outcome == SCE_MAP_PUT_REPLACED && *present == 0u,
           "a present key is replaced by the zero value");
    if (present != NULL) {
        *present = 11u;
    }
    expect(small_entries(&map, keys, values) == 3u && keys[0] == 1u && values[0] == 11u && keys[1] == 2u &&
               values[1] == 20u && keys[2] == 3u && values[2] == 30u,
           "a key put in place goes last, and a replaced one keeps its place");
    memcpy(&before, &map, sizeof(map));
    outcome = SCE_MAP_PUT_INSERTED;
    expect(small_map_put_entry(&map, 4u, &outcome) == NULL && outcome == SCE_MAP_PUT_FULL, "a fourth key is full");
    expect(memcmp(&map, &before, sizeof(map)) == 0, "a full map is as it was");
}

// The value of `regions` at `region`, or NULL.
static face_map_t *faces_of(region_map_t *regions, uint16_t region) {
    return region_map_value_mut(regions, &region, NULL);
}

// The value of `faces` at `face`, read as an expression reads it: whether it is held, and
// what it is.
static bool face_holds(const face_map_t *faces, uint32_t face, uint32_t value) {
    const sce_map_found_t found = sce_map_lookup(faces, SCE_MAP_KEY_UINT(face), sce_map_key_uint64);
    return found.found && *(const uint32_t *)found.value == value;
}

// docs/adr/0108, D12: a map whose values are maps. An entry put in place holds a started
// empty map under the seed drawn from the outer map's, a nested put writes it in place and
// answers the inner map's outcome, the outer map's order and index stay, a present key is
// replaced by the empty map, an absent outer key is no inner map, and the value a read at an
// absent key gives is a started empty map, which a read through finds nothing in.
static void a_map_of_maps_writes_its_inner_maps_in_place(void) {
    static region_map_t regions;
    static region_map_t before;
    sce_map_put_outcome_t outcome = SCE_MAP_PUT_FULL;
    region_map_start(&regions, SEED);
    // The value a read at an absent key gives is started.
    const sce_map_found_t missing = sce_map_lookup(&regions, SCE_MAP_KEY_UINT(5), sce_map_key_uint64);
    expect(!missing.found && missing.value == (const void *)&regions.absent, "an absent region gives the absent map");
    expect(regions.absent.core.layout == face_map_layout(), "the absent value is a started face map");
    expect(!sce_map_holds(missing.value, SCE_MAP_KEY_UINT(1), sce_map_key_uint64) && sce_map_count(missing.value) == 0u,
           "has and len through the absent value find nothing");
    expect(same_seed(regions.absent.core.seed, sce_map_seed_of_inner(SEED)), "the absent map is seeded from the outer");
    // An entry put in place.
    face_map_t *faces = region_map_put_entry(&regions, 1u, &outcome);
    expect(faces != NULL && outcome == SCE_MAP_PUT_INSERTED, "region 1 is inserted");
    if (faces == NULL) {
        return;
    }
    expect(faces->core.layout == face_map_layout() && sce_map_count(faces) == 0u, "region 1 holds a started empty map");
    expect(same_seed(faces->core.seed, sce_map_seed_of_inner(SEED)), "region 1's map is seeded from the outer");
    expect(!same_seed(faces->core.seed, SEED), "an inner seed is not the outer seed");
    expect(face_map_put(faces, 10u, 100u) == SCE_MAP_PUT_INSERTED, "face 10 is put into region 1");
    expect(region_map_put_entry(&regions, 2u, &outcome) != NULL && outcome == SCE_MAP_PUT_INSERTED,
           "region 2 is inserted");
    // A nested put through the mutable lookup leaves the outer map as it was.
    memcpy(&before, &regions, sizeof(regions));
    face_map_t *found = faces_of(&regions, 1u);
    expect(found == faces, "the mutable lookup finds region 1's map where it stands");
    expect(face_map_put(found, 11u, 110u) == SCE_MAP_PUT_INSERTED, "face 11 is put in place");
    expect(face_map_put(found, 12u, 120u) == SCE_MAP_PUT_INSERTED, "face 12 is put in place");
    expect(face_map_put(found, 13u, 130u) == SCE_MAP_PUT_FULL, "a fourth face answers the inner map's full");
    expect(memcmp(&regions.core, &before.core, sizeof(regions.core)) == 0 &&
               memcmp(regions.index, before.index, sizeof(regions.index)) == 0,
           "a nested put leaves the outer order and index as they were");
    const sce_map_found_t through = sce_map_lookup(&regions, SCE_MAP_KEY_UINT(1), sce_map_key_uint64);
    expect(through.found && face_holds(through.value, 10u, 100u) && face_holds(through.value, 11u, 110u) &&
               face_holds(through.value, 12u, 120u),
           "a read through the outer map finds each face");
    expect(faces_of(&regions, 3u) == NULL, "an absent region is no inner map to write");
    // A full outer map refuses a third region and is as it was.
    memcpy(&before, &regions, sizeof(regions));
    expect(region_map_put_entry(&regions, 3u, &outcome) == NULL && outcome == SCE_MAP_PUT_FULL, "region 3 is full");
    expect(memcmp(&regions, &before, sizeof(regions)) == 0, "a full map of maps is as it was");
    // A present region put again holds the empty map, in its place.
    face_map_t *emptied = region_map_put_entry(&regions, 1u, &outcome);
    expect(emptied == faces && outcome == SCE_MAP_PUT_REPLACED, "region 1 again is replaced where it stands");
    expect(sce_map_count(faces) == 0u && faces->core.layout == face_map_layout() &&
               !sce_map_holds(faces, SCE_MAP_KEY_UINT(10), sce_map_key_uint64),
           "a replaced region holds a started empty map");
    expect(sce_map_first(&regions) != SCE_MAP_NO_ENTRY &&
               *(const uint16_t *)sce_map_key_at(&regions, sce_map_first(&regions)) == 1u,
           "the replaced region keeps its place first");
}

// docs/adr/0108, D12 items 4 and 7: a put of no value puts the empty map, a map of maps taken
// whole (`prefix##_assign`) keys each inner map from its own seed, and the absent value two levels down is
// started under a seed drawn once per depth.
static void a_map_of_maps_is_started_and_taken_whole_at_every_depth(void) {
    static region_map_t regions;
    static region_map_t copy;
    static world_map_t world;
    static peers_map_t peers;
    sce_map_put_outcome_t outcome = SCE_MAP_PUT_FULL;
    region_map_start(&regions, SEED);
    expect(region_map_put_entry(&regions, 1u, &outcome) != NULL && outcome == SCE_MAP_PUT_INSERTED,
           "a put of no value inserts");
    face_map_t *faces = faces_of(&regions, 1u);
    expect(faces != NULL && faces->core.layout == face_map_layout() && sce_map_count(faces) == 0u,
           "a put of no value holds the empty map");
    if (faces == NULL) {
        return;
    }
    expect(face_map_put(faces, 7u, 70u) == SCE_MAP_PUT_INSERTED, "face 7 is put");
    region_map_start(&copy, OTHER_SEED);
    region_map_assign(&copy, &regions);
    const face_map_t *copied = faces_of(&copy, 1u);
    expect(copied != NULL && copied != faces && face_holds(copied, 7u, 70u), "the copy holds region 1's faces");
    expect(copied != NULL && same_seed(copied->core.seed, sce_map_seed_of_inner(OTHER_SEED)),
           "the copy's inner map is seeded from the copy");
    // Two levels down.
    world_map_start(&world, SEED);
    const sce_map_seed_t depth1 = sce_map_seed_of_inner(SEED);
    const sce_map_seed_t depth2 = sce_map_seed_of_inner(depth1);
    expect(world.absent.core.layout == region_map_layout() && world.absent.absent.core.layout == face_map_layout(),
           "the absent value is started at every depth");
    expect(same_seed(world.absent.core.seed, depth1) && same_seed(world.absent.absent.core.seed, depth2),
           "each depth's seed is drawn from the one above it");
    expect(!same_seed(depth1, depth2), "two depths are keyed apart");
    const sce_map_found_t region = sce_map_lookup(&world, SCE_MAP_KEY_UINT(4), sce_map_key_uint64);
    const sce_map_found_t face = sce_map_lookup(region.value, SCE_MAP_KEY_UINT(9), sce_map_key_uint64);
    expect(!region.found && !face.found && !sce_map_holds(face.value, SCE_MAP_KEY_UINT(1), sce_map_key_uint64),
           "a read two levels through absent keys finds nothing");
    region_map_t *inner = world_map_put_entry(&world, 1u, &outcome);
    expect(inner != NULL && outcome == SCE_MAP_PUT_INSERTED && inner->absent.core.layout == face_map_layout(),
           "a region put into the world holds its own started absent value");
    // A map of sets.
    peers_map_start(&peers, SEED);
    expect(peers.absent.core.layout == peer_set_layout(), "the absent value of a map of sets is a started set");
    peer_set_t *known = peers_map_put_entry(&peers, 3u, &outcome);
    expect(known != NULL && outcome == SCE_MAP_PUT_INSERTED, "an entry of a map of sets is inserted");
    if (known != NULL) {
        expect(peer_set_put(known, 42u) == SCE_MAP_PUT_INSERTED, "a peer is put into the set in place");
        expect(sce_map_holds(sce_map_lookup(&peers, SCE_MAP_KEY_UINT(3), sce_map_key_uint64).value,
                             SCE_MAP_KEY_UINT(42), sce_map_key_uint64),
               "a read through the map of sets finds the peer");
    }
}

// The entries of a lent map of the type `order_map` and those of a map of it that holds its
// own arrays are alike: the same keys and values in the same order.
static bool walks_alike(const void *owned, const void *lent) {
    uint32_t a = sce_map_first(owned);
    uint32_t b = sce_map_first(lent);
    while (a != SCE_MAP_NO_ENTRY && b != SCE_MAP_NO_ENTRY) {
        if (*(const uint16_t *)sce_map_key_at(owned, a) != *(const uint16_t *)sce_map_key_at(lent, b) ||
            *(const uint32_t *)sce_map_value_at(owned, a) != *(const uint32_t *)sce_map_value_at(lent, b)) {
            return false;
        }
        a = sce_map_next(owned, a);
        b = sce_map_next(lent, b);
    }
    return a == SCE_MAP_NO_ENTRY && b == SCE_MAP_NO_ENTRY && sce_map_count(owned) == sce_map_count(lent);
}

// docs/adr/0154, D1 and D2: a lent map answers what the map that holds its own arrays answers.
// Many operations run on a map of the bound 12, on a lent map of 12 slots that keeps no index
// and on one that keeps an index; after each the three answer the same outcome and hold the
// same entries in the same order, each key is found in each or in none, and the slot each lent
// map answered for a key it holds names that key's entry, while a slot read for an entry
// removed or cleared since names none.
static void a_lent_map_answers_what_a_map_that_holds_its_arrays_answers(void) {
    enum { BOUND = 12, KEYS = 24, STEPS = 20000, FORMS = 2 };

    static order_map_t owned;
    static order_map_lent_t lent[FORMS];
    static order_map_lent_slot_t runs[FORMS][BOUND];
    static uint32_t cells[2u * BOUND];
    sce_map_slot_t held[FORMS][KEYS];
    uint64_t source = UINT64_C(0x2545f4914f6cdd1d);
    bool kept = true;
    order_map_start(&owned, SEED);
    expect(order_map_init_over(&lent[0], SEED, runs[0], BOUND, BOUND), "a map lent its bound and no index is made");
    expect(order_map_init_over_indexed(&lent[1], SEED, runs[1], BOUND, cells, 2u * BOUND, BOUND),
           "a map lent its bound and an index is made");
    for (size_t form = 0u; form < FORMS; ++form) {
        for (size_t key = 0u; key < KEYS; ++key) {
            held[form][key] = sce_slot_index_none();
        }
    }
    for (int step = 0; step < STEPS && kept; ++step) {
        const uint64_t draw = xorshift(&source);
        const uint16_t key = (uint16_t)(draw % KEYS);
        const uint32_t value = (uint32_t)(draw >> 32);
        const uint64_t op = (draw >> 8) % 16u;
        if (op <= 8u) {
            const sce_map_put_outcome_t expected = order_map_put(&owned, key, value);
            for (size_t form = 0u; form < FORMS; ++form) {
                sce_map_slot_t slot = sce_slot_index(0u, 0u);
                kept = kept && order_map_lent_put_slot(&lent[form], key, value, &slot) == expected;
                if (expected == SCE_MAP_PUT_FULL) {
                    kept = kept && sce_slot_index_equal(slot, sce_slot_index_none());
                } else {
                    // A replaced value stays in the slot its key was put in.
                    kept = kept && (expected == SCE_MAP_PUT_INSERTED || sce_slot_index_equal(slot, held[form][key]));
                    held[form][key] = slot;
                }
            }
        } else if (op <= 14u) {
            const sce_map_remove_outcome_t expected = order_map_remove(&owned, key);
            for (size_t form = 0u; form < FORMS; ++form) {
                kept = kept && order_map_lent_remove(&lent[form], key) == expected;
                kept = kept && sce_map_at_slot(&lent[form], held[form][key]) == SCE_MAP_NO_ENTRY;
            }
        } else {
            sce_map_clear(&owned);
            for (size_t form = 0u; form < FORMS; ++form) {
                sce_map_clear(&lent[form]);
                for (size_t gone = 0u; gone < KEYS; ++gone) {
                    kept = kept && sce_map_at_slot(&lent[form], held[form][gone]) == SCE_MAP_NO_ENTRY;
                }
            }
        }
        for (size_t form = 0u; form < FORMS; ++form) {
            kept = kept && walks_alike(&owned, &lent[form]);
            for (uint16_t probe = 0u; kept && probe < KEYS; ++probe) {
                const sce_map_found_t want = sce_map_lookup(&owned, &probe, NULL);
                const sce_map_found_t got = sce_map_lookup(&lent[form], &probe, NULL);
                kept = want.found == got.found &&
                       (!got.found || *(const uint32_t *)got.value == *(const uint32_t *)want.value);
                if (kept && got.found) {
                    const uint32_t at = sce_map_at_slot(&lent[form], held[form][probe]);
                    kept = at != SCE_MAP_NO_ENTRY && *(const uint16_t *)sce_map_key_at(&lent[form], at) == probe &&
                           sce_slot_index_equal(sce_map_slot_of(&lent[form], &probe, NULL), held[form][probe]);
                }
            }
        }
        kept = kept && lent[0].core.tombstones == 0u && lent[1].core.tombstones <= lent[1].core.live;
        if (!kept) {
            (void)fprintf(stderr, "FAIL: a lent map and the map that holds its arrays part at step %d\n", step);
            failures++;
        }
    }
}

// docs/adr/0154, D1: a lent map takes no more entries than the slots it was lent, and a put of
// another key into it answers `full` and leaves it as it was. A limit past the bound, a run of
// slots shorter than the limit, a run of cells shorter than twice it, a missing run and a
// layout of a map that holds its own arrays are refused, the map as it was; a map lent no slot
// is made, holds nothing, and answers `full`.
static void a_lent_map_takes_no_more_than_the_slots_it_was_lent(void) {
    static small_map_lent_t map;
    static small_map_lent_t before;
    static small_map_lent_slot_t runs[3];
    static uint32_t cells[6];
    static small_map_t owned;
    small_map_start(&owned, SEED);
    expect(sce_map_limit(&owned) == 3u, "the limit of a map that holds its arrays is its bound");
    for (int indexed = 0; indexed < 2; ++indexed) {
        const bool made = indexed != 0 ? small_map_init_over_indexed(&map, SEED, runs, 3u, cells, 4u, 2u)
                                       : small_map_init_over(&map, SEED, runs, 3u, 2u);
        expect(made && sce_map_limit(&map) == 2u, "a map lent two of three slots is made with the limit 2");
        expect(small_map_lent_put(&map, 1u, 10u) == SCE_MAP_PUT_INSERTED, "1 is inserted");
        expect(small_map_lent_put(&map, 2u, 20u) == SCE_MAP_PUT_INSERTED, "2 is inserted");
        memcpy(&before, &map, sizeof(map));
        expect(small_map_lent_put(&map, 3u, 30u) == SCE_MAP_PUT_FULL, "a third key is full below the bound");
        expect(memcmp(&map, &before, sizeof(map)) == 0, "a full lent map is as it was");
        expect(small_map_lent_put(&map, 2u, 21u) == SCE_MAP_PUT_REPLACED, "a full lent map replaces a key it holds");
        memcpy(&before, &map, sizeof(map));
        expect(!small_map_init_over(&map, SEED, runs, 3u, 4u), "a limit past the bound is refused");
        expect(!small_map_init_over(&map, SEED, runs, 2u, 3u), "a run of slots shorter than the limit is refused");
        expect(!small_map_init_over(&map, SEED, NULL, 3u, 1u), "a missing run of slots is refused");
        expect(!small_map_init_over_indexed(&map, SEED, runs, 3u, cells, 5u, 3u),
               "a run of cells shorter than twice the limit is refused");
        expect(!small_map_init_over_indexed(&map, SEED, runs, 3u, NULL, 6u, 1u), "a missing run of cells is refused");
        expect(!sce_map_start_over(&map, small_map_layout(), SEED, runs, 3u, cells, 6u, 1u),
               "the layout of a map that holds its arrays is refused");
        expect(memcmp(&map, &before, sizeof(map)) == 0, "a refused start leaves the map as it was");
    }
    expect(small_map_init_over(&map, SEED, NULL, 0u, 0u), "a map lent no slot is made");
    expect(sce_map_limit(&map) == 0u && sce_map_count(&map) == 0u, "a map lent no slot holds nothing");
    expect(small_map_lent_put(&map, 1u, 10u) == SCE_MAP_PUT_FULL, "a map lent no slot is full");
    expect(!sce_map_holds(&map, SCE_MAP_KEY_UINT(1), sce_map_key_uint64), "a map lent no slot holds no key");
    expect(small_map_init_over_indexed(&map, SEED, NULL, 0u, NULL, 0u, 0u), "a map lent no slot and no cell is made");
    expect(small_map_lent_put(&map, 1u, 10u) == SCE_MAP_PUT_FULL, "a map lent no slot and no cell is full");
    expect(!sce_map_lookup(&map, SCE_MAP_KEY_UINT(1), sce_map_key_uint64).found, "it finds no key");
}

// docs/adr/0154, D2: an entry stays in the slot it was put in until it is removed, and the slot
// a host read for it names it while it is there. A remove moves the slot's generation on, so
// the slot read before names nothing, even once another entry is put in it; a clear moves the
// generation of every slot that held an entry, and the puts after it take the slots from the
// first. A slot the map never took, and any slot of a map that holds its own arrays, name none.
static void a_slot_kept_past_its_entry_names_none(void) {
    static small_map_lent_t map;
    static small_map_lent_slot_t runs[3];
    static small_map_t owned;
    sce_map_slot_t one = sce_slot_index_none();
    sce_map_slot_t two = sce_slot_index_none();
    sce_map_slot_t again = sce_slot_index_none();
    sce_map_slot_t three = sce_slot_index_none();
    expect(small_map_init_over(&map, SEED, runs, 3u, 3u), "a map lent three slots is made");
    expect(small_map_lent_put_slot(&map, 1u, 10u, &one) == SCE_MAP_PUT_INSERTED, "1 is inserted");
    expect(one.slot == 0u && one.reserved == 0u && one.generation == 0u, "1 is held in slot 0 at generation 0");
    expect(small_map_lent_put_slot(&map, 2u, 20u, &two) == SCE_MAP_PUT_INSERTED, "2 is inserted");
    expect(two.slot == 1u && two.generation == 0u, "2 is held in slot 1 at generation 0");
    expect(small_map_lent_put_slot(&map, 1u, 11u, &again) == SCE_MAP_PUT_REPLACED, "1 again is replaced");
    expect(sce_slot_index_equal(again, one), "a replaced value stays in its key's slot");
    expect(sce_slot_index_equal(sce_map_slot_of(&map, SCE_MAP_KEY_UINT(1), sce_map_key_uint64), one),
           "the slot of 1 is read by a probe of another width");
    const uint32_t at = sce_map_at_slot(&map, one);
    expect(at != SCE_MAP_NO_ENTRY && *(const uint8_t *)sce_map_value_at(&map, at) == 11u, "slot 0 names 1's entry");
    expect(sce_slot_index_equal(sce_map_slot_at(&map, at), one), "the entry's position reads its slot");
    expect(small_map_lent_remove(&map, 1u) == SCE_MAP_REMOVE_REMOVED, "1 is removed");
    expect(sce_map_at_slot(&map, one) == SCE_MAP_NO_ENTRY, "the slot read for 1 names nothing once 1 is removed");
    expect(runs[0].generation == 1u, "the remove moved slot 0's generation on");
    expect(small_map_lent_put_slot(&map, 3u, 30u, &three) == SCE_MAP_PUT_INSERTED, "3 is inserted");
    expect(three.slot == 0u && three.generation == 1u, "3 takes the freed slot 0 at its next generation");
    expect(sce_map_at_slot(&map, one) == SCE_MAP_NO_ENTRY, "the slot read for 1 does not name 3");
    expect(sce_map_at_slot(&map, sce_slot_index(2u, 0u)) == SCE_MAP_NO_ENTRY, "a slot never taken names nothing");
    expect(sce_slot_index_equal(sce_map_slot_of(&map, SCE_MAP_KEY_UINT(9), sce_map_key_uint64), sce_slot_index_none()),
           "an absent key is held in no slot");
    sce_map_clear(&map);
    expect(sce_map_at_slot(&map, two) == SCE_MAP_NO_ENTRY && sce_map_at_slot(&map, three) == SCE_MAP_NO_ENTRY,
           "a clear leaves no slot read before it naming an entry");
    expect(runs[0].generation == 2u && runs[1].generation == 1u, "a clear moved each used slot's generation on");
    sce_map_slot_t first = sce_slot_index_none();
    sce_map_slot_t second = sce_slot_index_none();
    sce_map_slot_t third = sce_slot_index_none();
    expect(small_map_lent_put_slot(&map, 7u, 70u, &first) == SCE_MAP_PUT_INSERTED &&
               small_map_lent_put_slot(&map, 8u, 80u, &second) == SCE_MAP_PUT_INSERTED &&
               small_map_lent_put_slot(&map, 9u, 90u, &third) == SCE_MAP_PUT_INSERTED,
           "a cleared map takes its limit again");
    expect(first.slot == 0u && first.generation == 2u && second.slot == 1u && second.generation == 1u &&
               third.slot == 2u && third.generation == 0u,
           "the puts after a clear take the slots from the first");
    small_map_start(&owned, SEED);
    expect(small_map_put(&owned, 1u, 10u) == SCE_MAP_PUT_INSERTED, "1 is put into a map that holds its arrays");
    expect(sce_slot_index_equal(sce_map_slot_at(&owned, sce_map_first(&owned)), sce_slot_index_none()) &&
               sce_map_at_slot(&owned, sce_slot_index(0u, 0u)) == SCE_MAP_NO_ENTRY,
           "a map that holds its arrays names no slot");
}

// docs/adr/0154, D2 as amended 2026-12-05: a slot whose generation would wrap is retired. A
// remove or a clear that moves a slot to the retired generation puts it on no free list, so no
// put takes it again and it counts as taken toward the limit: a map holding fewer entries than
// its limit then answers `full` once every other slot is taken. Held of both lent forms.
static void a_slot_whose_generation_would_wrap_is_retired(void) {
    static small_map_lent_t map;
    static small_map_lent_slot_t runs[2];
    static uint32_t cells[4];
    for (int indexed = 0; indexed < 2; ++indexed) {
        sce_map_slot_t slot = sce_slot_index_none();
        const bool made = indexed != 0 ? small_map_init_over_indexed(&map, SEED, runs, 2u, cells, 4u, 2u)
                                       : small_map_init_over(&map, SEED, runs, 2u, 2u);
        expect(made, "a map lent two slots is made");
        expect(small_map_lent_put_slot(&map, 1u, 10u, &slot) == SCE_MAP_PUT_INSERTED && slot.slot == 0u,
               "1 is held in slot 0");
        runs[0].generation = SCE_SLOT_GENERATION_RETIRED - 1u;
        expect(small_map_lent_remove(&map, 1u) == SCE_MAP_REMOVE_REMOVED, "1 is removed");
        expect(runs[0].generation == SCE_SLOT_GENERATION_RETIRED && map.core.free == SCE_MAP_NO_ENTRY,
               "slot 0 freed at the last generation is retired and on no free list");
        expect(small_map_lent_put_slot(&map, 2u, 20u, &slot) == SCE_MAP_PUT_INSERTED && slot.slot == 1u,
               "2 takes slot 1, not the retired slot 0");
        expect(small_map_lent_put(&map, 3u, 30u) == SCE_MAP_PUT_FULL && sce_map_count(&map) == 1u,
               "a map with a retired slot is full below its limit");
        expect(sce_map_at_slot(&map, sce_slot_index(0u, SCE_SLOT_GENERATION_RETIRED)) == SCE_MAP_NO_ENTRY,
               "a retired slot names nothing");
        sce_map_clear(&map);
        expect(small_map_lent_put_slot(&map, 4u, 40u, &slot) == SCE_MAP_PUT_INSERTED && slot.slot == 1u &&
                   slot.generation == 1u,
               "a clear gives back slot 1 and not the retired slot");
        expect(small_map_lent_put(&map, 5u, 50u) == SCE_MAP_PUT_FULL, "a retired slot stays taken after a clear");
        // A clear that frees a slot at the last generation retires it too.
        runs[1].generation = SCE_SLOT_GENERATION_RETIRED - 1u;
        sce_map_clear(&map);
        expect(runs[1].generation == SCE_SLOT_GENERATION_RETIRED && map.core.free == SCE_MAP_NO_ENTRY,
               "a clear that frees slot 1 at the last generation retires it");
        expect(small_map_lent_put(&map, 6u, 60u) == SCE_MAP_PUT_FULL && sce_map_count(&map) == 0u,
               "a map whose every slot is retired is full and empty");
    }
}

// docs/adr/0154, D3: a walk's copy of a lent map is kept in the map of the same key, value and
// bound that holds its own arrays, and holds the lent map's entries in its order, whatever the
// lent map is written after.
static void a_copy_for_a_walk_of_a_lent_map_holds_it_as_it_was(void) {
    static small_map_lent_t map;
    static small_map_lent_slot_t runs[3];
    static small_map_t walked;
    static small_map_t owned;
    uint8_t keys[3];
    uint8_t values[3];
    expect(small_map_init_over(&map, SEED, runs, 3u, 3u), "a map lent three slots is made");
    expect(small_map_lent_put(&map, 1u, 10u) == SCE_MAP_PUT_INSERTED, "1 is inserted");
    expect(small_map_lent_put(&map, 2u, 20u) == SCE_MAP_PUT_INSERTED, "2 is inserted");
    expect(small_map_lent_put(&map, 3u, 30u) == SCE_MAP_PUT_INSERTED, "3 is inserted");
    expect(small_map_lent_remove(&map, 2u) == SCE_MAP_REMOVE_REMOVED, "2 is removed");
    expect(small_map_lent_put(&map, 4u, 40u) == SCE_MAP_PUT_INSERTED, "4 takes the slot 2 gave back");
    sce_map_copy_for_walk(&walked, &map);
    expect(walked.core.layout == small_map_layout(), "the copy is a map that holds its arrays");
    expect(small_map_lent_remove(&map, 1u) == SCE_MAP_REMOVE_REMOVED, "1 is removed from the lent map");
    expect(small_map_lent_put(&map, 5u, 50u) == SCE_MAP_PUT_INSERTED, "5 is put into the lent map");
    expect(small_entries(&walked, keys, values) == 3u && keys[0] == 1u && values[0] == 10u && keys[1] == 3u &&
               values[1] == 30u && keys[2] == 4u && values[2] == 40u,
           "the copy walks 1, 3, 4 with their values");
    // A lent map is taken whole into a map that holds its arrays, and back.
    small_map_start(&owned, OTHER_SEED);
    sce_map_assign(&owned, &map);
    expect(small_entries(&owned, keys, values) == 3u && keys[0] == 3u && keys[1] == 4u && keys[2] == 5u,
           "a lent map assigned into a map that holds its arrays keeps its order");
    expect(small_map_put(&owned, 6u, 60u) == SCE_MAP_PUT_FULL && small_map_remove(&owned, 3u) == SCE_MAP_REMOVE_REMOVED,
           "the place is full, and 3 is removed from it");
    sce_map_assign(&map, &owned);
    expect(small_entries(&map, keys, values) == 2u && keys[0] == 4u && keys[1] == 5u &&
               sce_map_holds(&map, SCE_MAP_KEY_UINT(5), sce_map_key_uint64),
           "a map assigned into a lent map is held there in its order");
}

// docs/adr/0154, D1: a lent set is put and probed as a set is, and a lent map of maps starts
// the value a read at an absent key gives and each inner map put in place, under the seed
// drawn from its own.
static void a_lent_set_and_a_lent_map_of_maps_are_written_as_owned_ones_are(void) {
    static tag_set_lent_t tags;
    static tag_set_lent_slot_t tag_runs[3];
    static uint32_t tag_cells[6];
    static region_map_lent_t regions;
    static region_map_lent_slot_t region_runs[2];
    sce_map_slot_t slot = sce_slot_index_none();
    sce_map_put_outcome_t outcome = SCE_MAP_PUT_FULL;
    expect(tag_set_init_over_indexed(&tags, SEED, tag_runs, 3u, tag_cells, 6u, 2u), "a set lent two slots is made");
    expect(tag_set_lent_put(&tags, word8("red")) == SCE_MAP_PUT_INSERTED, "red is inserted");
    expect(tag_set_lent_put_slot(&tags, word8("blue"), &slot) == SCE_MAP_PUT_INSERTED && slot.slot == 1u,
           "blue is inserted in slot 1");
    expect(tag_set_lent_put(&tags, word8("red")) == SCE_MAP_PUT_REPLACED, "red again is replaced");
    expect(tag_set_lent_put(&tags, word8("green")) == SCE_MAP_PUT_FULL, "a third tag is full at the limit");
    expect(sce_map_holds(&tags, SCE_MAP_KEY_TEXT("blue"), sce_map_key_text_at), "the set holds blue");
    expect(tag_set_lent_remove(&tags, word8("red")) == SCE_MAP_REMOVE_REMOVED, "red is removed");
    expect(!sce_map_holds(&tags, SCE_MAP_KEY_TEXT("red"), sce_map_key_text_at), "the set holds no red");
    expect(region_map_init_over(&regions, SEED, region_runs, 2u, 2u), "a map of maps lent two slots is made");
    expect(regions.absent.core.layout == face_map_layout() &&
               same_seed(regions.absent.core.seed, sce_map_seed_of_inner(SEED)),
           "the absent value of a lent map of maps is a started face map");
    face_map_t *faces = region_map_lent_put_entry(&regions, 1u, &outcome);
    expect(faces != NULL && outcome == SCE_MAP_PUT_INSERTED, "region 1 is inserted");
    if (faces == NULL) {
        return;
    }
    expect(faces->core.layout == face_map_layout() && same_seed(faces->core.seed, sce_map_seed_of_inner(SEED)),
           "region 1 holds a started face map seeded from the outer");
    expect(face_map_put(faces, 10u, 100u) == SCE_MAP_PUT_INSERTED, "face 10 is put into region 1 in place");
    const sce_map_found_t through = sce_map_lookup(&regions, SCE_MAP_KEY_UINT(1), sce_map_key_uint64);
    expect(through.found && face_holds(through.value, 10u, 100u), "a read through the lent map finds face 10");
}

// docs/adr/0108, D13 item 2: a map whose values are records that hold maps. The record a read
// at an absent key gives, and the record of an entry put in place, hold started empty maps,
// each under a seed of its own drawn from the outer map's; a record assigned into an entry
// whole is a copy that keeps what it held and its seeds, written apart from the record it
// copied; the map is taken whole with each record as it holds it; and the lent map of the same
// type starts its records the same way.
static void a_map_of_records_that_hold_maps_starts_each_map_where_it_stands(void) {
    static hat_map_t hats;
    static hat_map_t copy;
    static hat_t hat;
    static hat_map_lent_t lent;
    static hat_map_lent_slot_t lent_runs[2];
    const uint16_t first = 1u;
    const sce_map_seed_t inner = sce_map_seed_of_inner(SEED);
    sce_map_put_outcome_t outcome = SCE_MAP_PUT_FULL;
    hat_map_start(&hats, SEED);
    // The record a read at an absent key gives holds started maps.
    const sce_map_found_t missing = sce_map_lookup(&hats, SCE_MAP_KEY_UINT(5), sce_map_key_uint64);
    const hat_t *absent = (const hat_t *)missing.value;
    expect(!missing.found && absent == &hats.absent, "an absent hat gives the absent record");
    expect(hats.absent.faces.core.layout == face_map_layout() && hats.absent.peers.core.layout == peer_set_layout(),
           "each map of the absent record is started");
    expect(same_seed(hats.absent.faces.core.seed, sce_map_seed_derive(inner, 1u)) &&
               same_seed(hats.absent.peers.core.seed, sce_map_seed_derive(inner, 2u)),
           "each map of the absent record is seeded apart, from the outer map");
    expect(sce_map_count(&absent->faces) == 0u &&
               !sce_map_holds(&absent->peers, SCE_MAP_KEY_UINT(1), sce_map_key_uint64),
           "len and has through the absent record find nothing");
    // An entry put in place holds a record of started empty maps.
    hat_t *held = hat_map_put_entry(&hats, 1u, &outcome);
    expect(held != NULL && outcome == SCE_MAP_PUT_INSERTED, "hat 1 is inserted");
    if (held == NULL) {
        return;
    }
    expect(held->id == 0u && held->faces.core.layout == face_map_layout() && sce_map_count(&held->faces) == 0u &&
               held->peers.core.layout == peer_set_layout(),
           "hat 1 holds started empty maps");
    expect(same_seed(held->faces.core.seed, sce_map_seed_derive(inner, 1u)), "hat 1's maps are seeded from the outer");
    // A record assigned whole is a copy that keeps what it held and its seeds.
    hat.id = 7u;
    hat_start_maps(&hat, OTHER_SEED);
    expect(face_map_put(&hat.faces, 10u, 100u) == SCE_MAP_PUT_INSERTED, "face 10 is put into the record");
    *held = hat;
    expect(held->id == 7u && face_holds(&held->faces, 10u, 100u), "the entry holds the record's faces");
    expect(same_seed(held->faces.core.seed, sce_map_seed_derive(OTHER_SEED, 1u)),
           "the copy keeps the seed of the record it copies");
    // The copy is written where it stands, apart from the record it copied.
    hat_t *found = hat_map_value_mut(&hats, &first, NULL);
    expect(found == held, "the mutable lookup finds hat 1 where it stands");
    expect(face_map_put(&found->faces, 11u, 110u) == SCE_MAP_PUT_INSERTED, "face 11 is put in place");
    expect(peer_set_put(&found->peers, 42u) == SCE_MAP_PUT_INSERTED, "a peer is put in place");
    expect(sce_map_count(&hat.faces) == 1u && !face_holds(&hat.faces, 11u, 110u), "the record put is as it was");
    const sce_map_found_t through = sce_map_lookup(&hats, SCE_MAP_KEY_UINT(1), sce_map_key_uint64);
    const hat_t *seen = (const hat_t *)through.value;
    expect(through.found && face_holds(&seen->faces, 11u, 110u) &&
               sce_map_holds(&seen->peers, SCE_MAP_KEY_UINT(42), sce_map_key_uint64),
           "a read through the map finds what was put in place");
    // The map taken whole holds each record as it was held, and its own absent record.
    hat_map_start(&copy, OTHER_SEED);
    hat_map_assign(&copy, &hats);
    const hat_t *copied = hat_map_value_mut(&copy, &first, NULL);
    expect(copied != NULL && copied != held && copied->id == 7u && face_holds(&copied->faces, 10u, 100u) &&
               face_holds(&copied->faces, 11u, 110u),
           "the copy holds hat 1 whole");
    expect(copy.absent.faces.core.layout == face_map_layout() && sce_map_count(&copy.absent.faces) == 0u,
           "the copy's absent record is its own, started empty");
    // A present key put again holds a record of started empty maps, in its place.
    hat_t *emptied = hat_map_put_entry(&hats, 1u, &outcome);
    expect(emptied == held && outcome == SCE_MAP_PUT_REPLACED, "hat 1 again is replaced where it stands");
    expect(emptied->id == 0u && emptied->faces.core.layout == face_map_layout() && sce_map_count(&emptied->faces) == 0u,
           "a replaced hat holds started empty maps");
    // The lent map of the same type.
    expect(hat_map_init_over(&lent, SEED, lent_runs, 2u, 2u), "a map of records lent two slots is made");
    expect(lent.absent.faces.core.layout == face_map_layout() && lent.absent.peers.core.layout == peer_set_layout(),
           "the absent record of a lent map is started");
    hat_t *lent_hat = hat_map_lent_put_entry(&lent, 3u, &outcome);
    expect(lent_hat != NULL && outcome == SCE_MAP_PUT_INSERTED, "hat 3 is inserted into the lent map");
    if (lent_hat != NULL) {
        expect(lent_hat->peers.core.layout == peer_set_layout() &&
                   same_seed(lent_hat->faces.core.seed, sce_map_seed_derive(inner, 1u)),
               "a record put into the lent map holds started maps seeded from the outer");
    }
}

// The keys of a map of `uint16_t` keys in order, written into `keys`, which holds `most`:
// how many the walk met.
static size_t keys_walked(const void *map, uint16_t *keys, size_t most) {
    size_t n = 0u;
    for (uint32_t at = sce_map_first(map); at != SCE_MAP_NO_ENTRY; at = sce_map_next(map, at)) {
        if (n < most) {
            keys[n] = *(const uint16_t *)sce_map_key_at(map, at);
        }
        ++n;
    }
    return n;
}

// docs/adr/0207, D5: the sorted positions of an ordered map. Read from the first slot on, the
// `prev` of the slots names the slot of each entry in the order the links walk, and no slot
// past the entries. `slots` is the map's first slot, each of `slot_size` bytes.
static bool positions_follow_the_walk(const void *map, const void *slots, size_t slot_size) {
    uint32_t place = 0u;
    for (uint32_t at = sce_map_first(map); at != SCE_MAP_NO_ENTRY; at = sce_map_next(map, at)) {
        const void *slot = (const unsigned char *)slots + (size_t)place * slot_size;
        if (((const sce_map_links_t *)slot)->prev != at) {
            return false;
        }
        ++place;
    }
    return place == sce_map_count(map);
}

// docs/adr/0207, D1 and D4: a map whose type names its order is walked in it. Keys put out of
// order are walked in order, a replaced key keeps its place, a full map answers `full`, is
// as it was and calls no comparison, a removed key put again takes its place by its key and
// not the last, and a cleared map orders the keys put after.
static void an_ordered_map_is_walked_in_the_order_of_its_comparison(void) {
    static sorted_small_map_t map;
    static sorted_small_map_t before;
    uint8_t keys[3];
    uint8_t values[3];
    sorted_small_map_start(&map, SEED);
    expect(sorted_small_map_put(&map, 2u, 20u) == SCE_MAP_PUT_INSERTED, "2 is inserted");
    expect(sorted_small_map_put(&map, 3u, 30u) == SCE_MAP_PUT_INSERTED, "3 is inserted");
    expect(sorted_small_map_put(&map, 1u, 10u) == SCE_MAP_PUT_INSERTED, "1 is inserted");
    expect(small_entries(&map, keys, values) == 3u && keys[0] == 1u && values[0] == 10u && keys[1] == 2u &&
               values[1] == 20u && keys[2] == 3u && values[2] == 30u,
           "keys put out of order are walked in the order of the comparison");
    before_calls = 0u;
    expect(sorted_small_map_put(&map, 2u, 21u) == SCE_MAP_PUT_REPLACED && before_calls == 0u,
           "2 again is replaced, and no comparison is called");
    expect(small_entries(&map, keys, values) == 3u && keys[0] == 1u && keys[1] == 2u && values[1] == 21u &&
               keys[2] == 3u,
           "a replaced key keeps its place");
    memcpy(&before, &map, sizeof(map));
    expect(sorted_small_map_put(&map, 0u, 5u) == SCE_MAP_PUT_FULL, "a fourth key is full");
    expect(memcmp(&map, &before, sizeof(map)) == 0 && before_calls == 0u,
           "a full ordered map is as it was and calls no comparison");
    expect(sorted_small_map_remove(&map, 1u) == SCE_MAP_REMOVE_REMOVED && before_calls == 0u,
           "1 is removed, and no comparison is called");
    expect(sorted_small_map_remove(&map, 1u) == SCE_MAP_REMOVE_ABSENT, "1 again is absent");
    expect(small_entries(&map, keys, values) == 2u && keys[0] == 2u && keys[1] == 3u, "the others keep their order");
    expect(sorted_small_map_put(&map, 1u, 12u) == SCE_MAP_PUT_INSERTED && before_calls != 0u,
           "1 is inserted again, by the comparison");
    expect(small_entries(&map, keys, values) == 3u && keys[0] == 1u && values[0] == 12u && keys[1] == 2u &&
               values[1] == 21u && keys[2] == 3u && values[2] == 30u,
           "a removed key put again takes its place by its key, not the last");
    expect(sce_map_holds(&map, SCE_MAP_KEY_UINT(3), sce_map_key_uint64) &&
               !sce_map_holds(&map, SCE_MAP_KEY_UINT(0), sce_map_key_uint64),
           "an ordered map finds a key as every map does");
    expect(positions_follow_the_walk(&map, map.slots, sizeof(map.slots[0])), "the positions name the walk");
    sce_map_clear(&map);
    expect(sce_map_count(&map) == 0u && sce_map_first(&map) == SCE_MAP_NO_ENTRY, "a cleared ordered map is empty");
    expect(sorted_small_map_put(&map, 5u, 50u) == SCE_MAP_PUT_INSERTED, "a cleared map takes 5");
    expect(sorted_small_map_put(&map, 4u, 40u) == SCE_MAP_PUT_INSERTED, "and 4");
    expect(small_entries(&map, keys, values) == 2u && keys[0] == 4u && values[0] == 40u && keys[1] == 5u &&
               values[1] == 50u,
           "a cleared map orders the keys put after");
    // The order is kept beside the entries and in no member of its own.
    expect(sizeof(sorted_small_map_t) == sizeof(small_map_t) &&
               sizeof(sorted_small_map_lent_slot_t) == sizeof(small_map_lent_slot_t),
           "an ordered map is as large as the map of the put order of its key, value and bound");
}

// docs/adr/0207, D4 and D5: the order survives any sequence of puts, removes and clears, in
// every storage. Many operations run on an ordered map that holds its arrays, on a lent one
// that keeps no index and on a lent one that keeps an index, and on a list kept sorted by the
// comparison; after each every map holds the list's entries in the list's order, its
// positions name its walk, and each key is found exactly where the list holds it. A put of
// an absent key calls the comparison at most once for each halving of the entries held, and
// at least once into a map that holds any; a replace, a full put, a remove, a clear, a walk
// and a lookup call none.
static void an_ordered_map_keeps_its_order_through_any_sequence_in_every_storage(void) {
    enum { BOUND = 12, KEYS = 24, STEPS = 20000, FORMS = 3 };

    static sorted_map_t owned;
    static sorted_map_lent_t lent[2];
    static sorted_map_lent_slot_t runs[2][BOUND];
    static uint32_t cells[2u * BOUND];
    void *maps[FORMS];
    const void *slots[FORMS];
    size_t slot_sizes[FORMS];
    uint16_t model_keys[BOUND];
    uint32_t model_values[BOUND];
    size_t model_len = 0u;
    uint64_t source = UINT64_C(0xd1b54a32d192ed03);
    bool kept = true;
    sorted_map_start(&owned, SEED);
    expect(sorted_map_init_over(&lent[0], SEED, runs[0], BOUND, BOUND), "an ordered map lent no index is made");
    expect(sorted_map_init_over_indexed(&lent[1], SEED, runs[1], BOUND, cells, 2u * BOUND, BOUND),
           "an ordered map lent an index is made");
    maps[0] = &owned;
    slots[0] = owned.slots;
    slot_sizes[0] = sizeof(owned.slots[0]);
    for (size_t form = 1u; form < FORMS; ++form) {
        maps[form] = &lent[form - 1u];
        slots[form] = runs[form - 1u];
        slot_sizes[form] = sizeof(runs[0][0]);
    }
    for (int step = 0; step < STEPS && kept; ++step) {
        const uint64_t draw = xorshift(&source);
        const uint16_t key = (uint16_t)(draw % KEYS);
        const uint32_t value = (uint32_t)(draw >> 32);
        const uint64_t op = (draw >> 8) % 16u;
        size_t at = 0u;
        while (at < model_len && model_keys[at] != key) {
            ++at;
        }
        if (op <= 8u) {
            sce_map_put_outcome_t expected;
            // How many times a binary search over the entries held may call the comparison.
            unsigned most = 0u;
            if (at < model_len) {
                model_values[at] = value;
                expected = SCE_MAP_PUT_REPLACED;
            } else if (model_len == BOUND) {
                expected = SCE_MAP_PUT_FULL;
            } else {
                size_t place = 0u;
                while (place < model_len && model_keys[place] > key) {
                    ++place;
                }
                for (size_t i = model_len; i > place; --i) {
                    model_keys[i] = model_keys[i - 1u];
                    model_values[i] = model_values[i - 1u];
                }
                model_keys[place] = key;
                model_values[place] = value;
                for (size_t held = model_len; held != 0u; held /= 2u) {
                    ++most;
                }
                ++model_len;
                expected = SCE_MAP_PUT_INSERTED;
            }
            for (size_t form = 0u; form < FORMS; ++form) {
                before_calls = 0u;
                kept = kept && sce_map_put(maps[form], &key, sizeof(key), &value, sizeof(value)) == expected &&
                       before_calls <= most && (before_calls == 0u) == (most == 0u);
            }
        } else if (op <= 14u) {
            sce_map_remove_outcome_t expected = SCE_MAP_REMOVE_ABSENT;
            if (at < model_len) {
                for (size_t i = at + 1u; i < model_len; ++i) {
                    model_keys[i - 1u] = model_keys[i];
                    model_values[i - 1u] = model_values[i];
                }
                --model_len;
                expected = SCE_MAP_REMOVE_REMOVED;
            }
            before_calls = 0u;
            for (size_t form = 0u; form < FORMS; ++form) {
                kept = kept && sce_map_remove(maps[form], &key, NULL) == expected;
            }
            kept = kept && before_calls == 0u;
        } else {
            model_len = 0u;
            before_calls = 0u;
            for (size_t form = 0u; form < FORMS; ++form) {
                sce_map_clear(maps[form]);
            }
            kept = kept && before_calls == 0u;
        }
        before_calls = 0u;
        for (size_t form = 0u; form < FORMS; ++form) {
            size_t walked = 0u;
            kept = kept && sce_map_count(maps[form]) == model_len;
            for (uint32_t pos = sce_map_first(maps[form]); kept && pos != SCE_MAP_NO_ENTRY;
                 pos = sce_map_next(maps[form], pos)) {
                kept = walked < model_len && *(const uint16_t *)sce_map_key_at(maps[form], pos) == model_keys[walked] &&
                       *(const uint32_t *)sce_map_value_at(maps[form], pos) == model_values[walked];
                ++walked;
            }
            kept = kept && walked == model_len && positions_follow_the_walk(maps[form], slots[form], slot_sizes[form]);
            for (uint16_t probe = 0u; kept && probe < KEYS; ++probe) {
                size_t held = 0u;
                while (held < model_len && model_keys[held] != probe) {
                    ++held;
                }
                const sce_map_found_t found = sce_map_lookup(maps[form], &probe, NULL);
                kept = found.found == (held < model_len) &&
                       (!found.found || *(const uint32_t *)found.value == model_values[held]);
            }
        }
        kept = kept && before_calls == 0u;
        if (!kept) {
            (void)fprintf(stderr, "FAIL: an ordered map and its sorted reference part at step %d\n", step);
            failures++;
        }
    }
}

// docs/adr/0207, D3 and D5: a comparison that is no order can misplace an entry in the walk
// and can do nothing else. The same operations run on a map whose comparison is no order and
// on a map of the put order; after each the two answer the same outcome, hold the same
// number of entries, find each key in both or in neither with the same value, and the walk of
// the first meets each entry it holds once.
static void a_comparison_that_is_no_order_loses_no_entry(void) {
    enum { BOUND = 12, KEYS = 24, STEPS = 20000 };

    static unruly_map_t unruly;
    static order_map_t plain;
    uint16_t walked[BOUND];
    uint64_t source = UINT64_C(0x94d049bb133111eb);
    bool kept = true;
    unruly_map_start(&unruly, SEED);
    order_map_start(&plain, SEED);
    for (int step = 0; step < STEPS && kept; ++step) {
        const uint64_t draw = xorshift(&source);
        const uint16_t key = (uint16_t)(draw % KEYS);
        const uint32_t value = (uint32_t)(draw >> 32);
        const uint64_t op = (draw >> 8) % 16u;
        if (op <= 8u) {
            kept = unruly_map_put(&unruly, key, value) == order_map_put(&plain, key, value);
        } else if (op <= 14u) {
            kept = unruly_map_remove(&unruly, key) == order_map_remove(&plain, key);
        } else {
            sce_map_clear(&unruly);
            sce_map_clear(&plain);
        }
        const size_t met = keys_walked(&unruly, walked, BOUND);
        kept = kept && met == sce_map_count(&plain) && met == sce_map_count(&unruly) &&
               positions_follow_the_walk(&unruly, unruly.slots, sizeof(unruly.slots[0]));
        for (size_t i = 0u; kept && i < met; ++i) {
            for (size_t j = i + 1u; kept && j < met; ++j) {
                kept = walked[i] != walked[j];
            }
        }
        for (uint16_t probe = 0u; kept && probe < KEYS; ++probe) {
            const sce_map_found_t want = sce_map_lookup(&plain, &probe, NULL);
            const sce_map_found_t got = sce_map_lookup(&unruly, &probe, NULL);
            kept = want.found == got.found &&
                   (!got.found || *(const uint32_t *)got.value == *(const uint32_t *)want.value);
        }
        if (!kept) {
            (void)fprintf(stderr, "FAIL: a map of no order and a map of the put order part at step %d\n", step);
            failures++;
        }
    }
}

// docs/adr/0207, D1: a set whose type names its order is walked in it, a text key ordered as
// the set holds it, whatever the bound of the buffer it was put from, and a host's view begins
// at the first key of the order.
static void an_ordered_set_is_walked_in_the_order_of_its_comparison(void) {
    static sorted_tag_set_t tags;
    const sce_static_string_4_t cyan = word4("cyan");
    const char *walked[3];
    size_t n = 0u;
    sorted_tag_set_start(&tags, SEED);
    expect(sorted_tag_set_put(&tags, word8("red")) == SCE_MAP_PUT_INSERTED, "red is inserted");
    expect(sorted_tag_set_put(&tags, word8("blue")) == SCE_MAP_PUT_INSERTED, "blue is inserted");
    expect(sorted_tag_set_put(&tags, word8("red")) == SCE_MAP_PUT_REPLACED, "red again is replaced");
    expect(sce_map_put(&tags, &cyan, sizeof(cyan), NULL, 0u) == SCE_MAP_PUT_INSERTED,
           "cyan is inserted from a buffer of a smaller bound");
    expect(sorted_tag_set_put(&tags, word8("pink")) == SCE_MAP_PUT_FULL, "pink is full");
    for (uint32_t at = sce_map_first(&tags); at != SCE_MAP_NO_ENTRY && n < 3u; at = sce_map_next(&tags, at)) {
        walked[n++] = ((const sce_static_string_8_t *)sce_map_key_at(&tags, at))->data;
    }
    expect(n == 3u && strcmp(walked[0], "blue") == 0 && strcmp(walked[1], "cyan") == 0 && strcmp(walked[2], "red") == 0,
           "the set walks blue, cyan, red");
    expect(sorted_tag_set_remove(&tags, word8("cyan")) == SCE_MAP_REMOVE_REMOVED, "cyan is removed");
    expect(sorted_tag_set_put(&tags, word8("pink")) == SCE_MAP_PUT_INSERTED, "pink is inserted");
    n = 0u;
    for (uint32_t at = sce_map_first(&tags); at != SCE_MAP_NO_ENTRY && n < 3u; at = sce_map_next(&tags, at)) {
        walked[n++] = ((const sce_static_string_8_t *)sce_map_key_at(&tags, at))->data;
    }
    expect(n == 3u && strcmp(walked[0], "blue") == 0 && strcmp(walked[1], "pink") == 0 && strcmp(walked[2], "red") == 0,
           "the set walks blue, pink, red");
    const sorted_tag_set_view_t view = sorted_tag_set_view(&tags);
    expect(view.len == 3u && view.first != SCE_MAP_NO_ENTRY &&
               strcmp(view.entries[view.first - 1u].key.data, "blue") == 0,
           "the view begins at the first key of the order");
}

// docs/adr/0207, D1 and D4: a map taken whole into a place of its own order, and a copy for a
// walk, keep the order and call no comparison; the place then takes a key at its place by the
// comparison. Held of a place of a larger bound, of a lent map taken into a map that holds its
// arrays and back, and of the copy of each.
static void an_ordered_map_taken_whole_keeps_its_order_and_calls_no_comparison(void) {
    static sorted_map_t map;
    static sorted_map_t walked;
    static sorted_wide_map_t wide;
    static sorted_map_lent_t lent;
    static sorted_map_lent_slot_t runs[12];
    uint16_t keys[16];
    sorted_map_start(&map, SEED);
    sorted_wide_map_start(&wide, OTHER_SEED);
    expect(sorted_map_init_over(&lent, OTHER_SEED, runs, 12u, 12u), "an ordered map lent twelve slots is made");
    expect(sorted_map_put(&map, 3u, 30u) == SCE_MAP_PUT_INSERTED &&
               sorted_map_put(&map, 9u, 90u) == SCE_MAP_PUT_INSERTED &&
               sorted_map_put(&map, 5u, 50u) == SCE_MAP_PUT_INSERTED,
           "3, 9 and 5 are inserted");
    expect(sorted_wide_map_put(&wide, 100u, 1u) == SCE_MAP_PUT_INSERTED, "the place holds an entry before");
    before_calls = 0u;
    sce_map_assign(&wide, &map);
    expect(before_calls == 0u, "a map taken whole calls no comparison");
    expect(keys_walked(&wide, keys, 16u) == 3u && keys[0] == 9u && keys[1] == 5u && keys[2] == 3u,
           "the place walks 9, 5, 3");
    expect(positions_follow_the_walk(&wide, wide.slots, sizeof(wide.slots[0])), "the place's positions name its walk");
    expect(sorted_wide_map_put(&wide, 7u, 70u) == SCE_MAP_PUT_INSERTED && before_calls != 0u,
           "the place takes 7 by the comparison");
    expect(keys_walked(&wide, keys, 16u) == 4u && keys[0] == 9u && keys[1] == 7u && keys[2] == 5u && keys[3] == 3u,
           "the place walks 9, 7, 5, 3");
    // A copy for a walk holds the map as it was.
    before_calls = 0u;
    sce_map_copy_for_walk(&walked, &map);
    expect(sorted_map_remove(&map, 9u) == SCE_MAP_REMOVE_REMOVED, "9 is removed from the map");
    expect(before_calls == 0u && keys_walked(&walked, keys, 16u) == 3u && keys[0] == 9u && keys[1] == 5u &&
               keys[2] == 3u,
           "the copy walks 9, 5, 3 and calls no comparison");
    // Into a lent map and back, and the copy of the lent map.
    sce_map_assign(&lent, &map);
    expect(before_calls == 0u && keys_walked(&lent, keys, 16u) == 2u && keys[0] == 5u && keys[1] == 3u,
           "an ordered map assigned into a lent one is held there in its order");
    expect(sorted_map_lent_put(&lent, 4u, 40u) == SCE_MAP_PUT_INSERTED &&
               sorted_map_lent_put(&lent, 8u, 80u) == SCE_MAP_PUT_INSERTED,
           "the lent map takes 4 and 8");
    expect(keys_walked(&lent, keys, 16u) == 4u && keys[0] == 8u && keys[1] == 5u && keys[2] == 4u && keys[3] == 3u &&
               positions_follow_the_walk(&lent, runs, sizeof(runs[0])),
           "the lent map walks 8, 5, 4, 3");
    before_calls = 0u;
    sce_map_copy_for_walk(&walked, &lent);
    expect(sorted_map_lent_remove(&lent, 5u) == SCE_MAP_REMOVE_REMOVED, "5 is removed from the lent map");
    expect(walked.core.layout == sorted_map_layout() && keys_walked(&walked, keys, 16u) == 4u && keys[0] == 8u &&
               keys[1] == 5u && keys[2] == 4u && keys[3] == 3u,
           "the copy of the lent map walks 8, 5, 4, 3 in a map that holds its arrays");
    sce_map_assign(&map, &lent);
    expect(before_calls == 0u && keys_walked(&map, keys, 16u) == 3u && keys[0] == 8u && keys[1] == 4u &&
               keys[2] == 3u && positions_follow_the_walk(&map, map.slots, sizeof(map.slots[0])),
           "a lent ordered map assigned into a map that holds its arrays keeps its order");
}

// docs/adr/0207, D1: the order of a map of sets is its own, and the order of each set is the
// set's. A map of ordered sets is walked in its order whatever the order its keys were put
// in, each set in its own; taken whole it keeps both and calls no comparison, and the place
// then takes a key and a member at their places.
static void an_ordered_map_of_ordered_sets_keeps_each_order(void) {
    static sorted_peers_map_t peers;
    static sorted_peers_map_t copy;
    sce_map_put_outcome_t outcome = SCE_MAP_PUT_FULL;
    uint16_t members[4];
    sorted_peers_map_start(&peers, SEED);
    sorted_peers_map_start(&copy, OTHER_SEED);
    sorted_peer_set_t *two = sorted_peers_map_put_entry(&peers, 2u, &outcome);
    expect(two != NULL && outcome == SCE_MAP_PUT_INSERTED, "the set at 2 is inserted");
    sorted_peer_set_t *one = sorted_peers_map_put_entry(&peers, 1u, &outcome);
    expect(one != NULL && outcome == SCE_MAP_PUT_INSERTED, "the set at 1 is inserted");
    if (one == NULL || two == NULL) {
        return;
    }
    expect(sorted_peer_set_put(two, 10u) == SCE_MAP_PUT_INSERTED &&
               sorted_peer_set_put(two, 30u) == SCE_MAP_PUT_INSERTED &&
               sorted_peer_set_put(two, 20u) == SCE_MAP_PUT_INSERTED &&
               sorted_peer_set_put(one, 5u) == SCE_MAP_PUT_INSERTED,
           "the members are put in place");
    uint32_t at = sce_map_first(&peers);
    expect(at != SCE_MAP_NO_ENTRY && *(const uint8_t *)sce_map_key_at(&peers, at) == 1u &&
               *(const uint8_t *)sce_map_key_at(&peers, sce_map_next(&peers, at)) == 2u,
           "the map walks 1, 2");
    before_calls = 0u;
    sorted_peers_map_assign(&copy, &peers);
    expect(before_calls == 0u, "a map of sets taken whole calls no comparison");
    at = sce_map_first(&copy);
    expect(sce_map_count(&copy) == 2u && at != SCE_MAP_NO_ENTRY && *(const uint8_t *)sce_map_key_at(&copy, at) == 1u,
           "the copy walks from 1");
    const sce_map_found_t found = sce_map_lookup(&copy, SCE_MAP_KEY_UINT(2), sce_map_key_uint64);
    expect(found.found && keys_walked(found.value, members, 4u) == 3u && members[0] == 30u && members[1] == 20u &&
               members[2] == 10u,
           "the copy's set at 2 walks 30, 20, 10");
    expect(found.found &&
               same_seed(((const sorted_peer_set_t *)found.value)->core.seed, sce_map_seed_of_inner(OTHER_SEED)),
           "the copy's set is seeded from the copy");
    expect(sorted_peers_map_put_entry(&copy, 0u, &outcome) != NULL && outcome == SCE_MAP_PUT_INSERTED,
           "the copy takes the key 0");
    at = sce_map_first(&copy);
    expect(sce_map_count(&copy) == 3u && at != SCE_MAP_NO_ENTRY && *(const uint8_t *)sce_map_key_at(&copy, at) == 0u &&
               positions_follow_the_walk(&copy, copy.slots, sizeof(copy.slots[0])),
           "the copy walks from 0");
    sorted_peer_set_t *again = sorted_peers_map_value_mut(&copy, SCE_MAP_KEY_UINT(2), sce_map_key_uint64);
    expect(again != NULL && sorted_peer_set_put(again, 25u) == SCE_MAP_PUT_INSERTED &&
               keys_walked(again, members, 4u) == 4u && members[0] == 30u && members[1] == 25u && members[2] == 20u &&
               members[3] == 10u,
           "the copy's set takes 25 at its place");
}

// docs/adr/0207, D5 with docs/adr/0154, D2: a lent ordered map keeps its positions through a
// slot retired and a slot taken again. The positions stand in the slots by number, whatever
// each slot holds, so a retired slot keeps a position and a slot taken from the free list
// keeps the one it stood at.
static void a_lent_ordered_map_keeps_its_positions_past_a_retired_slot(void) {
    static sorted_small_map_lent_t map;
    static sorted_small_map_lent_slot_t runs[3];
    static uint32_t cells[6];
    uint8_t keys[3];
    uint8_t values[3];
    for (int indexed = 0; indexed < 2; ++indexed) {
        const bool made = indexed != 0 ? sorted_small_map_init_over_indexed(&map, SEED, runs, 3u, cells, 6u, 3u)
                                       : sorted_small_map_init_over(&map, SEED, runs, 3u, 3u);
        expect(made, "an ordered map lent three slots is made");
        expect(sorted_small_map_lent_put(&map, 2u, 20u) == SCE_MAP_PUT_INSERTED, "2 is held in slot 0");
        expect(sorted_small_map_lent_put(&map, 1u, 10u) == SCE_MAP_PUT_INSERTED, "1 is held in slot 1");
        runs[0].generation = SCE_SLOT_GENERATION_RETIRED - 1u;
        expect(sorted_small_map_lent_remove(&map, 2u) == SCE_MAP_REMOVE_REMOVED &&
                   runs[0].generation == SCE_SLOT_GENERATION_RETIRED,
               "2 is removed and its slot retired");
        expect(sorted_small_map_lent_put(&map, 3u, 30u) == SCE_MAP_PUT_INSERTED, "3 takes slot 2");
        expect(sorted_small_map_lent_put(&map, 0u, 5u) == SCE_MAP_PUT_FULL, "a map with a retired slot is full");
        expect(small_entries(&map, keys, values) == 2u && keys[0] == 1u && keys[1] == 3u &&
                   positions_follow_the_walk(&map, runs, sizeof(runs[0])),
               "the map walks 1, 3 past the retired slot");
        expect(sorted_small_map_lent_remove(&map, 1u) == SCE_MAP_REMOVE_REMOVED, "1 is removed");
        expect(sorted_small_map_lent_put(&map, 2u, 21u) == SCE_MAP_PUT_INSERTED, "2 takes the slot 1 gave back");
        expect(small_entries(&map, keys, values) == 2u && keys[0] == 2u && values[0] == 21u && keys[1] == 3u &&
                   positions_follow_the_walk(&map, runs, sizeof(runs[0])),
               "the map walks 2, 3");
        sce_map_clear(&map);
        expect(sorted_small_map_lent_put(&map, 9u, 90u) == SCE_MAP_PUT_INSERTED &&
                   sorted_small_map_lent_put(&map, 8u, 80u) == SCE_MAP_PUT_INSERTED,
               "a cleared map takes 9 and 8");
        expect(sorted_small_map_lent_put(&map, 7u, 70u) == SCE_MAP_PUT_FULL, "the retired slot stays taken");
        expect(small_entries(&map, keys, values) == 2u && keys[0] == 8u && keys[1] == 9u &&
                   positions_follow_the_walk(&map, runs, sizeof(runs[0])),
               "the map walks 8, 9");
    }
}

// docs/adr/0207, D1 with docs/adr/0108, D13 item 2: a map of records that hold maps whose type
// names its order. Records put in place out of order are walked in the order of the
// comparison, each holding started maps seeded from the outer map's, and what was written
// into a record in place stays with its key when later keys take their places around it; the
// map taken whole keeps the order and each record, and calls no comparison; and the lent map
// of the same type orders and starts its records the same way.
static void an_ordered_map_of_records_that_hold_maps_orders_and_starts_them(void) {
    static sorted_hat_map_t hats;
    static sorted_hat_map_t copy;
    static sorted_hat_map_lent_t lent;
    static sorted_hat_map_lent_slot_t lent_runs[3];
    const sce_map_seed_t inner = sce_map_seed_of_inner(SEED);
    sce_map_put_outcome_t outcome = SCE_MAP_PUT_FULL;
    uint16_t keys[3];
    sorted_hat_map_start(&hats, SEED);
    expect(hats.absent.faces.core.layout == face_map_layout() && hats.absent.peers.core.layout == peer_set_layout(),
           "each map of the absent record of an ordered map is started");
    hat_t *one = sorted_hat_map_put_entry(&hats, 1u, &outcome);
    expect(one != NULL && outcome == SCE_MAP_PUT_INSERTED, "hat 1 is inserted into the ordered map");
    if (one == NULL) {
        return;
    }
    expect(one->faces.core.layout == face_map_layout() &&
               same_seed(one->faces.core.seed, sce_map_seed_derive(inner, 1u)),
           "hat 1 holds started maps seeded from the outer");
    expect(face_map_put(&one->faces, 10u, 100u) == SCE_MAP_PUT_INSERTED, "face 10 is put into hat 1 in place");
    hat_t *three = sorted_hat_map_put_entry(&hats, 3u, &outcome);
    expect(three != NULL && outcome == SCE_MAP_PUT_INSERTED, "hat 3 is inserted into the ordered map");
    hat_t *two = sorted_hat_map_put_entry(&hats, 2u, &outcome);
    expect(two != NULL && outcome == SCE_MAP_PUT_INSERTED, "hat 2 is inserted into the ordered map");
    if (two == NULL || three == NULL) {
        return;
    }
    expect(two->peers.core.layout == peer_set_layout() && sce_map_count(&two->faces) == 0u &&
               sce_map_count(&three->faces) == 0u,
           "hats 2 and 3 hold started empty maps");
    expect(keys_walked(&hats, keys, 3u) == 3u && keys[0] == 3u && keys[1] == 2u && keys[2] == 1u,
           "hats put out of order are walked in the order of the comparison");
    expect(positions_follow_the_walk(&hats, hats.slots, sizeof(hats.slots[0])), "the positions name the walk");
    const sce_map_found_t found = sce_map_lookup(&hats, SCE_MAP_KEY_UINT(1), sce_map_key_uint64);
    expect(found.found && face_holds(&((const hat_t *)found.value)->faces, 10u, 100u),
           "hat 1 keeps what was written into it");
    // The map taken whole keeps the order and each record, and calls no comparison.
    sorted_hat_map_start(&copy, OTHER_SEED);
    before_calls = 0u;
    sorted_hat_map_assign(&copy, &hats);
    expect(before_calls == 0u, "an ordered map of records taken whole calls no comparison");
    expect(keys_walked(&copy, keys, 3u) == 3u && keys[0] == 3u && keys[1] == 2u && keys[2] == 1u,
           "the copy keeps the order");
    const sce_map_found_t copied = sce_map_lookup(&copy, SCE_MAP_KEY_UINT(1), sce_map_key_uint64);
    expect(copied.found && face_holds(&((const hat_t *)copied.value)->faces, 10u, 100u), "the copy holds hat 1 whole");
    // The lent map of the same type.
    expect(sorted_hat_map_init_over(&lent, SEED, lent_runs, 3u, 3u), "an ordered map of records lent slots is made");
    expect(lent.absent.faces.core.layout == face_map_layout(), "the absent record of the lent ordered map is started");
    hat_t *lent_one = sorted_hat_map_lent_put_entry(&lent, 1u, &outcome);
    hat_t *lent_two = sorted_hat_map_lent_put_entry(&lent, 2u, &outcome);
    expect(lent_one != NULL && lent_two != NULL && outcome == SCE_MAP_PUT_INSERTED, "hats 1 and 2 are lent slots");
    if (lent_one == NULL || lent_two == NULL) {
        return;
    }
    expect(lent_two->peers.core.layout == peer_set_layout() &&
               same_seed(lent_two->faces.core.seed, sce_map_seed_derive(inner, 1u)),
           "a record put into the lent ordered map holds started maps seeded from the outer");
    expect(keys_walked(&lent, keys, 3u) == 2u && keys[0] == 2u && keys[1] == 1u, "the lent map walks 2, 1");
}

// Whether two maps of `uint16_t` keys and `uint32_t` values hold the same entries in the same
// order.
static bool same_entries_in_order(const void *one, const void *other) {
    uint32_t a = sce_map_first(one);
    uint32_t b = sce_map_first(other);
    while (a != SCE_MAP_NO_ENTRY && b != SCE_MAP_NO_ENTRY) {
        if (*(const uint16_t *)sce_map_key_at(one, a) != *(const uint16_t *)sce_map_key_at(other, b) ||
            *(const uint32_t *)sce_map_value_at(one, a) != *(const uint32_t *)sce_map_value_at(other, b)) {
            return false;
        }
        a = sce_map_next(one, a);
        b = sce_map_next(other, b);
    }
    return a == SCE_MAP_NO_ENTRY && b == SCE_MAP_NO_ENTRY && sce_map_count(one) == sce_map_count(other);
}

// docs/adr/0161, D2: a search made once answers what a search made each time answers. On a map
// that holds its own arrays, on a lent map that keeps no index and on one that keeps an index,
// and on a map whose type names its order, each step searches a key once and reads it and puts
// it through what the search found, beside a twin of the same form that searches the key at
// every read and put: whether the key is held, its value, what the put did and the entries in
// order are the same after every step. A put through the search leaves it naming the key's
// entry, so a read through it reads the value put and a second put through it replaces that
// value; a full map answers `full` through it, and it still finds the key absent.
static void a_search_made_once_answers_what_a_search_made_each_time_answers(void) {
    enum { BOUND = 12, KEYS = 24, STEPS = 20000, FORMS = 4 };

    static order_map_t owned[2];
    static order_map_lent_t lent[2][2];
    static order_map_lent_slot_t runs[2][2][BOUND];
    static uint32_t cells[2][2u * BOUND];
    static sorted_map_t sorted[2];
    void *once[FORMS];
    void *each[FORMS];
    uint64_t source = UINT64_C(0x9e3779b97f4a7c15);
    bool kept = true;
    for (size_t twin = 0u; twin < 2u; ++twin) {
        order_map_start(&owned[twin], SEED);
        expect(order_map_init_over(&lent[twin][0], SEED, runs[twin][0], BOUND, BOUND),
               "a map lent its bound and no index is made");
        expect(order_map_init_over_indexed(&lent[twin][1], SEED, runs[twin][1], BOUND, cells[twin], 2u * BOUND, BOUND),
               "a map lent its bound and an index is made");
        sorted_map_start(&sorted[twin], SEED);
    }
    once[0] = &owned[0];
    once[1] = &lent[0][0];
    once[2] = &lent[0][1];
    once[3] = &sorted[0];
    each[0] = &owned[1];
    each[1] = &lent[1][0];
    each[2] = &lent[1][1];
    each[3] = &sorted[1];
    for (int step = 0; step < STEPS && kept; ++step) {
        const uint64_t draw = xorshift(&source);
        const uint16_t key = (uint16_t)(draw % KEYS);
        const uint32_t value = (uint32_t)(draw >> 32);
        const uint32_t again = value ^ UINT32_C(0x5a5a5a5a);
        const uint64_t op = (draw >> 8) % 16u;
        for (size_t form = 0u; form < FORMS && kept; ++form) {
            if (op <= 9u) {
                sce_map_search_t search = sce_map_find(once[form], &key, NULL);
                const sce_map_found_t through = sce_map_found_lookup(once[form], search);
                const sce_map_found_t searched = sce_map_lookup(each[form], &key, NULL);
                kept = kept && sce_map_found_holds(search) == sce_map_holds(each[form], &key, NULL);
                kept = kept && through.found == searched.found &&
                       (!through.found || *(const uint32_t *)through.value == *(const uint32_t *)searched.value);
                if (op <= 8u) {
                    const sce_map_put_outcome_t put =
                        sce_map_put_found(once[form], &search, &key, sizeof(key), &value, sizeof(value));
                    kept = kept && put == sce_map_put(each[form], &key, sizeof(key), &value, sizeof(value));
                    if (put == SCE_MAP_PUT_FULL) {
                        kept = kept && !sce_map_found_holds(search);
                    } else {
                        const sce_map_found_t put_there = sce_map_found_lookup(once[form], search);
                        kept = kept && sce_map_found_holds(search) && put_there.found &&
                               *(const uint32_t *)put_there.value == value;
                    }
                    if (put != SCE_MAP_PUT_FULL && op % 2u == 0u) {
                        kept =
                            kept &&
                            sce_map_put_found(once[form], &search, &key, sizeof(key), &again, sizeof(again)) ==
                                SCE_MAP_PUT_REPLACED &&
                            sce_map_put(each[form], &key, sizeof(key), &again, sizeof(again)) == SCE_MAP_PUT_REPLACED;
                    }
                }
            } else if (op <= 14u) {
                kept = kept && sce_map_remove(once[form], &key, NULL) == sce_map_remove(each[form], &key, NULL);
            } else {
                sce_map_clear(once[form]);
                sce_map_clear(each[form]);
            }
            kept = kept && same_entries_in_order(once[form], each[form]);
        }
    }
    expect(kept, "a search made once answers what a search made each time answers, in every storage");
}

// docs/adr/0175, D11: a map whose type takes its key by a pointer to it finds, replaces and
// removes the key a map that takes it by value would, in every shape, and keeps nothing of the
// pointer: the key the caller lent is written over after the put and the map still holds what
// it was put.
static void a_wide_key_lent_by_a_pointer_is_held_as_a_key_by_value_is(void) {
    static lent_key_map_t map;
    static lent_key_set_t set;
    static lent_key_peers_map_t peers;
    static lent_key_hat_map_t hats;
    lent_key_map_start(&map, SEED);
    lent_key_set_start(&set, SEED);
    lent_key_peers_map_start(&peers, SEED);
    lent_key_hat_map_start(&hats, SEED);
    sce_static_string_8_t key = word8("red");
    expect(lent_key_map_put(&map, &key, 1u) == SCE_MAP_PUT_INSERTED, "red is inserted");
    key = word8("blue");
    expect(lent_key_map_put(&map, &key, 2u) == SCE_MAP_PUT_INSERTED, "blue is inserted");
    key = word8("red");
    expect(lent_key_map_put(&map, &key, 3u) == SCE_MAP_PUT_REPLACED, "red again is replaced");
    key = word8("green");
    sce_map_put_outcome_t outcome = SCE_MAP_PUT_FULL;
    uint8_t *entry = lent_key_map_put_entry(&map, &key, &outcome);
    expect(entry != NULL && *entry == 0u && outcome == SCE_MAP_PUT_INSERTED, "green is put as its zero value");
    if (entry != NULL) {
        *entry = 4u;
    }
    key = word8("stale");
    const sce_map_found_t red = sce_map_lookup(&map, SCE_MAP_KEY_TEXT("red"), sce_map_key_text_at);
    const sce_map_found_t green = sce_map_lookup(&map, SCE_MAP_KEY_TEXT("green"), sce_map_key_text_at);
    expect(red.found && *(const uint8_t *)red.value == 3u, "red holds 3 after the lent key is written over");
    expect(green.found && *(const uint8_t *)green.value == 4u, "green holds what was written in place");
    key = word8("blue");
    expect(lent_key_map_remove(&map, &key) == SCE_MAP_REMOVE_REMOVED, "blue is removed");
    expect(lent_key_map_remove(&map, &key) == SCE_MAP_REMOVE_ABSENT, "blue again is absent");
    expect(sce_map_count(&map) == 2u, "red and green are held");

    key = word8("b");
    expect(lent_key_set_put(&set, &key) == SCE_MAP_PUT_INSERTED, "b is put into the set");
    key = word8("a");
    expect(lent_key_set_put(&set, &key) == SCE_MAP_PUT_INSERTED, "a is put into the set");
    expect(lent_key_set_put(&set, &key) == SCE_MAP_PUT_REPLACED, "a again is held already");
    const uint32_t first = sce_map_first(&set);
    expect(first != SCE_MAP_NO_ENTRY &&
               strcmp(((const sce_static_string_8_t *)sce_map_key_at(&set, first))->data, "a") == 0,
           "the set is walked in the order of its comparison");
    expect(lent_key_set_remove(&set, &key) == SCE_MAP_REMOVE_REMOVED && sce_map_count(&set) == 1u,
           "a is removed from the set");

    const pair_t one = {1u, 0u};
    peer_set_t *inner = lent_key_peers_map_put_entry(&peers, &one, &outcome);
    expect(inner != NULL && outcome == SCE_MAP_PUT_INSERTED && sce_map_count(inner) == 0u,
           "the set at a record key is started empty");
    if (inner != NULL) {
        expect(peer_set_put(inner, 7u) == SCE_MAP_PUT_INSERTED, "the inner set takes 7");
    }
    expect(sce_map_holds(&peers, &one, NULL) && lent_key_peers_map_remove(&peers, &one) == SCE_MAP_REMOVE_REMOVED,
           "the record key is found and removed");

    hat_t *hat = lent_key_hat_map_put_entry(&hats, &one, &outcome);
    expect(hat != NULL && outcome == SCE_MAP_PUT_INSERTED && hat->peers.core.layout == peer_set_layout(),
           "the record at a record key holds started maps");
    expect(lent_key_hat_map_remove(&hats, &one) == SCE_MAP_REMOVE_REMOVED, "the record key is removed");
}

int main(void) {
    siphash_meets_the_reference_vectors();
    keys_are_equal_by_their_canonical_bytes();
    a_record_key_is_its_fields_in_order();
    a_map_keeps_the_order_its_keys_were_first_put();
    a_remove_moves_no_entry();
    order_survives_any_sequence_of_puts_removes_and_clears();
    keys_chosen_to_collide_under_one_seed_spread_under_another();
    a_rebuild_of_the_tombstones_keeps_every_lookup_right();
    a_set_holds_keys_in_the_order_they_were_first_put();
    the_reads_of_an_expression_answer_what_the_map_holds();
    a_map_assigned_into_a_larger_bound_keeps_its_entries_in_order();
    a_copy_for_a_walk_holds_the_map_as_it_was();
    the_seeds_of_a_machine_s_maps_are_drawn_apart();
    a_value_written_in_place_keeps_the_order_and_the_index();
    an_entry_put_in_place_answers_what_a_put_answers();
    a_map_of_maps_writes_its_inner_maps_in_place();
    a_map_of_maps_is_started_and_taken_whole_at_every_depth();
    a_lent_map_answers_what_a_map_that_holds_its_arrays_answers();
    a_lent_map_takes_no_more_than_the_slots_it_was_lent();
    a_slot_kept_past_its_entry_names_none();
    a_slot_whose_generation_would_wrap_is_retired();
    a_copy_for_a_walk_of_a_lent_map_holds_it_as_it_was();
    a_lent_set_and_a_lent_map_of_maps_are_written_as_owned_ones_are();
    a_map_of_records_that_hold_maps_starts_each_map_where_it_stands();
    an_ordered_map_is_walked_in_the_order_of_its_comparison();
    an_ordered_map_keeps_its_order_through_any_sequence_in_every_storage();
    a_comparison_that_is_no_order_loses_no_entry();
    an_ordered_set_is_walked_in_the_order_of_its_comparison();
    an_ordered_map_taken_whole_keeps_its_order_and_calls_no_comparison();
    an_ordered_map_of_ordered_sets_keeps_each_order();
    an_ordered_map_of_records_that_hold_maps_orders_and_starts_them();
    a_lent_ordered_map_keeps_its_positions_past_a_retired_slot();
    a_search_made_once_answers_what_a_search_made_each_time_answers();
    a_wide_key_lent_by_a_pointer_is_held_as_a_key_by_value_is();
    if (failures != 0) {
        (void)fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    return 0;
}
