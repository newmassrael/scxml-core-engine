/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * sce/c/forge/codec.h - the cursor's and the writer's QUIC variable-length
 * integers on their own (RFC 9000 section 16, docs/adr/0198). The two highest
 * bits of the first byte name a length of 1, 2, 4 or 8 bytes; a read takes
 * every length and holds the value to its width, and a write takes the
 * shortest length and refuses a value past 2^62 - 1. The vectors are RFC 9000
 * Appendix A.1's. What a generated codec does with them is the conformance
 * harness's (codec_quic_varint_positions), which this file does not repeat.
 */

#include "sce/c/forge/codec.h"

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

static const struct {
    uint8_t wire[8];
    size_t len;
    uint64_t value;
} rfc_vectors[] = {
    {{0xC2, 0x19, 0x7C, 0x5E, 0xFF, 0x14, 0xE8, 0x8C}, 8, UINT64_C(151288809941952652)},
    {{0x9D, 0x7F, 0x3E, 0x7D}, 4, UINT64_C(494878333)},
    {{0x7B, 0xBD}, 2, UINT64_C(15293)},
    {{0x25}, 1, UINT64_C(37)},
};

static void a_u64_reads_each_rfc_vector(void) {
    for (size_t i = 0; i < sizeof(rfc_vectors) / sizeof(rfc_vectors[0]); ++i) {
        sce_forge_cursor_t cursor = sce_forge_cursor_init(rfc_vectors[i].wire, rfc_vectors[i].len);
        uint64_t value = 0;
        CHECK(sce_forge_cursor_read_quic_varint_u64(&cursor, &value) == SCE_FORGE_CODEC_OK, "a u64 reads the vector");
        CHECK(value == rfc_vectors[i].value, "the value read is the vector's");
        CHECK(sce_forge_cursor_remaining(&cursor) == 0, "the read takes the whole integer");
    }
}

static void a_narrow_read_takes_a_value_it_holds_at_every_length(void) {
    static const uint8_t four[] = {0x9D, 0x7F, 0x3E, 0x7D};
    sce_forge_cursor_t u32 = sce_forge_cursor_init(four, sizeof(four));
    uint32_t value32 = 0;
    CHECK(sce_forge_cursor_read_quic_varint_u32(&u32, &value32) == SCE_FORGE_CODEC_OK && value32 == 494878333u,
          "a u32 reads 494878333 in four bytes");
    static const uint8_t two[] = {0x7B, 0xBD};
    sce_forge_cursor_t u16 = sce_forge_cursor_init(two, sizeof(two));
    uint16_t value16 = 0;
    CHECK(sce_forge_cursor_read_quic_varint_u16(&u16, &value16) == SCE_FORGE_CODEC_OK && value16 == 15293u,
          "a u16 reads 15293 in two bytes");
    static const uint8_t one[] = {0x25};
    sce_forge_cursor_t u8 = sce_forge_cursor_init(one, sizeof(one));
    uint8_t value8 = 0;
    CHECK(sce_forge_cursor_read_quic_varint_u8(&u8, &value8) == SCE_FORGE_CODEC_OK && value8 == 37u,
          "a u8 reads 37 in one byte");
    /* RFC 9000 A.1: 40 25 is 37 in two bytes, not the shortest, and read. */
    static const uint8_t padded[] = {0x40, 0x25};
    sce_forge_cursor_t padded8 = sce_forge_cursor_init(padded, sizeof(padded));
    CHECK(sce_forge_cursor_read_quic_varint_u8(&padded8, &value8) == SCE_FORGE_CODEC_OK && value8 == 37u,
          "a u8 reads 37 padded to two bytes");
    CHECK(sce_forge_cursor_remaining(&padded8) == 0, "the padded read takes both bytes");
    static const uint8_t eight[] = {0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF};
    sce_forge_cursor_t max8 = sce_forge_cursor_init(eight, sizeof(eight));
    CHECK(sce_forge_cursor_read_quic_varint_u8(&max8, &value8) == SCE_FORGE_CODEC_OK && value8 == 255u,
          "a u8 reads its largest value padded to eight bytes");
}

static void a_narrow_read_refuses_the_first_value_past_its_width(void) {
    static const uint8_t past8[] = {0x41, 0x00};
    sce_forge_cursor_t u8 = sce_forge_cursor_init(past8, sizeof(past8));
    uint8_t value8 = 0;
    CHECK(sce_forge_cursor_read_quic_varint_u8(&u8, &value8) == SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW, "256 is past a u8");
    static const uint8_t past16[] = {0x80, 0x01, 0x00, 0x00};
    sce_forge_cursor_t u16 = sce_forge_cursor_init(past16, sizeof(past16));
    uint16_t value16 = 0;
    CHECK(sce_forge_cursor_read_quic_varint_u16(&u16, &value16) == SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW,
          "65536 is past a u16");
    static const uint8_t past32[] = {0xC0, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00};
    sce_forge_cursor_t u32 = sce_forge_cursor_init(past32, sizeof(past32));
    uint32_t value32 = 0;
    CHECK(sce_forge_cursor_read_quic_varint_u32(&u32, &value32) == SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW,
          "2^32 is past a u32");
    CHECK(sce_forge_cursor_remaining(&u32) == 0, "a refused value is read past");
}

static void every_prefix_of_an_integer_needs_more_bytes(void) {
    for (size_t i = 0; i < sizeof(rfc_vectors) / sizeof(rfc_vectors[0]); ++i) {
        for (size_t cut = 0; cut < rfc_vectors[i].len; ++cut) {
            sce_forge_cursor_t cursor = sce_forge_cursor_init(rfc_vectors[i].wire, cut);
            uint64_t value = 0;
            CHECK(sce_forge_cursor_read_quic_varint_u64(&cursor, &value) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
                  "an input that ends inside the integer needs more bytes");
            CHECK(sce_forge_cursor_remaining(&cursor) == cut, "a read that needs more takes nothing");
        }
    }
}

static void a_write_takes_the_shortest_length(void) {
    for (size_t i = 0; i < sizeof(rfc_vectors) / sizeof(rfc_vectors[0]); ++i) {
        uint8_t buf[8] = {0};
        sce_forge_writer_t w = sce_forge_writer_init_buf(buf, sizeof(buf));
        CHECK(sce_forge_writer_write_quic_varint_u64(&w, rfc_vectors[i].value) == SCE_FORGE_CODEC_OK,
              "a u64 writes the vector's value");
        CHECK(sce_forge_writer_position(&w) == rfc_vectors[i].len, "the write is the vector's length");
        CHECK(memcmp(buf, rfc_vectors[i].wire, rfc_vectors[i].len) == 0, "the write is the vector's bytes");
    }

    static const struct {
        uint64_t value;
        size_t len;
    } edges[] = {
        {UINT64_C(63), 1},    {UINT64_C(64), 2},         {UINT64_C(16383), 2},
        {UINT64_C(16384), 4}, {UINT64_C(1073741823), 4}, {UINT64_C(1073741824), 8},
    };

    for (size_t i = 0; i < sizeof(edges) / sizeof(edges[0]); ++i) {
        sce_forge_writer_t counted = sce_forge_writer_init_counting();
        CHECK(sce_forge_writer_write_quic_varint_u64(&counted, edges[i].value) == SCE_FORGE_CODEC_OK &&
                  sce_forge_writer_position(&counted) == edges[i].len,
              "each length holds the values below the next");
    }
    uint8_t one[1] = {0};
    sce_forge_writer_t w8 = sce_forge_writer_init_buf(one, sizeof(one));
    CHECK(sce_forge_writer_write_quic_varint_u8(&w8, 37u) == SCE_FORGE_CODEC_OK && one[0] == 0x25u,
          "a u8 writes 37 in one byte");
    uint8_t two[2] = {0};
    sce_forge_writer_t w16 = sce_forge_writer_init_buf(two, sizeof(two));
    CHECK(sce_forge_writer_write_quic_varint_u16(&w16, 15293u) == SCE_FORGE_CODEC_OK && two[0] == 0x7Bu &&
              two[1] == 0xBDu,
          "a u16 writes 15293 in two bytes");
    uint8_t four[4] = {0};
    sce_forge_writer_t w32 = sce_forge_writer_init_buf(four, sizeof(four));
    CHECK(sce_forge_writer_write_quic_varint_u32(&w32, 494878333u) == SCE_FORGE_CODEC_OK && four[0] == 0x9Du &&
              four[3] == 0x7Du,
          "a u32 writes 494878333 in four bytes");
}

static void a_u64_write_refuses_a_value_past_62_bits(void) {
    uint8_t buf[8] = {0};
    sce_forge_writer_t w = sce_forge_writer_init_buf(buf, sizeof(buf));
    CHECK(sce_forge_writer_write_quic_varint_u64(&w, SCE_FORGE_QUIC_VARINT_MAX) == SCE_FORGE_CODEC_OK,
          "2^62 - 1 is written");
    static const uint8_t all_ones[] = {0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF};
    CHECK(memcmp(buf, all_ones, sizeof(all_ones)) == 0, "2^62 - 1 is eight bytes of ones");
    sce_forge_writer_t past = sce_forge_writer_init_buf(buf, sizeof(buf));
    CHECK(sce_forge_writer_write_quic_varint_u64(&past, SCE_FORGE_QUIC_VARINT_MAX + 1u) ==
              SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW,
          "2^62 is refused");
    CHECK(sce_forge_writer_position(&past) == 0u, "a refused value writes nothing");
    sce_forge_writer_t top = sce_forge_writer_init_buf(buf, sizeof(buf));
    CHECK(sce_forge_writer_write_quic_varint_u64(&top, UINT64_MAX) == SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW,
          "2^64 - 1 is refused");
}

static void a_write_with_no_room_writes_nothing(void) {
    uint8_t buf[3] = {0};
    sce_forge_writer_t w = sce_forge_writer_init_buf(buf, sizeof(buf));
    CHECK(sce_forge_writer_write_quic_varint_u32(&w, 494878333u) == SCE_FORGE_CODEC_BUFFER_OVERFLOW,
          "four bytes do not fit in three");
    CHECK(sce_forge_writer_position(&w) == 0u, "the integer is written whole or not at all");
}

int main(void) {
    a_u64_reads_each_rfc_vector();
    a_narrow_read_takes_a_value_it_holds_at_every_length();
    a_narrow_read_refuses_the_first_value_past_its_width();
    every_prefix_of_an_integer_needs_more_bytes();
    a_write_takes_the_shortest_length();
    a_u64_write_refuses_a_value_past_62_bits();
    a_write_with_no_room_writes_nothing();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    puts("quic_varint_runtime_test: all checks passed");
    return 0;
}
