/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * sce/c/forge/cross.h — the crossing read's interpreter on its own
 * (docs/adr/0072, amendment of 2026-12-15): the programs and frames the Rust
 * runtime's own tests of `sce_forge_runtime::cross` read, each read here to
 * the same verdict and the same bytes. What a generated codec does with it is
 * `crossed_arm_test.c`'s.
 */

#include "sce/c/forge/cross.h"

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

#define END ((uint64_t)SCE_FORGE_CROSS_END)
#define TAKE ((uint64_t)SCE_FORGE_CROSS_TAKE)
#define PICK ((uint64_t)SCE_FORGE_CROSS_PICK)
#define WORD ((uint64_t)SCE_FORGE_CROSS_WORD)
#define ZINT ((uint64_t)SCE_FORGE_CROSS_ZINT)
#define SKIP ((uint64_t)SCE_FORGE_CROSS_SKIP)
#define LIST ((uint64_t)SCE_FORGE_CROSS_LIST)
#define CHAIN ((uint64_t)SCE_FORGE_CROSS_CHAIN)
#define VARIANT ((uint64_t)SCE_FORGE_CROSS_VARIANT)
#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

/* The verdict of crossing `frame` by the routine at `at`, and in `*consumed`
 * the bytes it read past where it read past them. */
static sce_forge_codec_status_t crossing(const uint64_t *program, size_t count, size_t at, const uint8_t *frame,
                                         size_t len, size_t *consumed) {
    sce_forge_cursor_t c = sce_forge_cursor_init(frame, len);
    const uint8_t *body = NULL;
    size_t n = 0;
    const sce_forge_codec_status_t st = sce_forge_cross(&c, program, count, at, &body, &n);
    *consumed = st == SCE_FORGE_CODEC_OK ? n : 0;
    if (st == SCE_FORGE_CODEC_OK && (body != frame || c.pos != n)) {
        ++failures;
        fprintf(stderr, "FAIL the bytes crossed are not the frame's first %zu\n", n);
    }
    if (st != SCE_FORGE_CODEC_OK && c.pos != 0) {
        ++failures;
        fprintf(stderr, "FAIL a refused crossing moved the cursor to %zu\n", c.pos);
    }
    return st;
}

/* A routine of a flags byte whose bit 0 gates a ZInt length and the bytes it
 * counts, then a ZInt kept nowhere. */
static const uint64_t GATED_ZINT[] = {
    WORD | ((uint64_t)1 << 32),
    ZINT | ((uint64_t)1 << 8) | ((uint64_t)1 << 16),
    (uint64_t)1 << 8,
    1,
    SKIP | ((uint64_t)1 << 8) | ((uint64_t)1 << 16),
    (uint64_t)1 << 8,
    1,
    UINT64_MAX,
    0,
    ZINT | ((uint64_t)0xFF << 16),
    END,
};

static void a_gated_length_is_read_where_its_gate_holds_and_skipped_where_not(void) {
    size_t n = 0;
    static const uint8_t on[] = {0x01, 0x02, 0xAA, 0xBB, 0x05};
    CHECK(crossing(GATED_ZINT, COUNT(GATED_ZINT), 0, on, sizeof on, &n) == SCE_FORGE_CODEC_OK && n == 5,
          "the gated length counts the bytes after it");
    static const uint8_t off[] = {0x00, 0x05, 0x99};
    CHECK(crossing(GATED_ZINT, COUNT(GATED_ZINT), 0, off, sizeof off, &n) == SCE_FORGE_CODEC_OK && n == 2,
          "a closed gate reads no length");
}

static void a_length_past_the_frame_needs_more_bytes(void) {
    size_t n = 0;
    static const uint8_t frame[] = {0x01, 0x05, 0xAA};
    CHECK(crossing(GATED_ZINT, COUNT(GATED_ZINT), 0, frame, sizeof frame, &n) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
          "a length past the frame needs more bytes");
}

static void a_zint_the_frame_ends_inside_needs_more_bytes(void) {
    static const uint64_t p[] = {ZINT | ((uint64_t)0xFF << 16), END};
    size_t n = 0;
    static const uint8_t cut[] = {0x80};
    CHECK(crossing(p, COUNT(p), 0, cut, sizeof cut, &n) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
          "a ZInt cut short needs more bytes");
    static const uint8_t longest[] = {0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF};
    CHECK(crossing(p, COUNT(p), 0, longest, sizeof longest, &n) == SCE_FORGE_CODEC_OK && n == 9,
          "no ZInt is longer than nine bytes");
}

static void a_negative_length_is_out_of_range(void) {
    /* WORD slot 0, then SKIP by slot 0 minus 2. */
    static const uint64_t p[] = {WORD | ((uint64_t)1 << 32), SKIP, UINT64_MAX, ~(uint64_t)1, END};
    size_t n = 0;
    static const uint8_t short_one[] = {0x01, 0xAA};
    CHECK(crossing(p, COUNT(p), 0, short_one, sizeof short_one, &n) == SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE,
          "a length less than its addend takes is out of range");
    static const uint8_t three[] = {0x03, 0xAA};
    CHECK(crossing(p, COUNT(p), 0, three, sizeof three, &n) == SCE_FORGE_CODEC_OK && n == 2,
          "a length of three less two is one byte");
}

/* A chain of one-byte entries whose bit 7 says another follows, each with a
 * ZInt when its bit 0 is set, then one byte after the chain. */
static void a_flag_chain_ends_at_the_entry_whose_flag_is_clear(void) {
    static const uint64_t p[] = {
        /* The routine of an entry, at 0. */
        WORD | ((uint64_t)1 << 32),
        ZINT | ((uint64_t)1 << 8) | ((uint64_t)0xFF << 16),
        (uint64_t)1 << 8,
        1,
        END,
        /* The chain, at 5. */
        CHAIN | ((uint64_t)1 << 24) | ((uint64_t)1 << 32) | ((uint64_t)1 << 40),
        0,
        0,
        0x80,
        0,
        0x7F,
        /* Watch identifier 0x01 into slot 0. */
        0x01,
        0,
        TAKE,
        1,
        END,
    };
    size_t n = 0;
    static const uint8_t frame[] = {0x81, 0x05, 0x02, 0x77};
    CHECK(crossing(p, COUNT(p), 5, frame, sizeof frame, &n) == SCE_FORGE_CODEC_OK && n == 4,
          "the chain ends at its second entry and the byte after it is read");
    static const uint8_t cut[] = {0x81, 0x05, 0x82};
    CHECK(crossing(p, COUNT(p), 5, cut, sizeof cut, &n) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
          "a chain whose last entry says another follows needs more bytes");
}

static void a_peeked_tag_names_the_arm_and_the_arm_reads_the_byte_again(void) {
    /* Arm 1 at 0: a byte and a ZInt. Arm 2 at 3: a byte and two bytes. */
    static const uint64_t p[] = {
        WORD | ((uint64_t)1 << 32),
        ZINT | ((uint64_t)0xFF << 16),
        END,
        WORD | ((uint64_t)0xFF << 16) | ((uint64_t)3 << 32),
        END,
        VARIANT | ((uint64_t)1 << 16) | ((uint64_t)2 << 24),
        0,
        0x1F,
        1,
        0,
        0,
        2,
        3,
        0,
        END,
    };
    size_t n = 0;
    static const uint8_t one[] = {0x01, 0x7F, 0xEE};
    CHECK(crossing(p, COUNT(p), 5, one, sizeof one, &n) == SCE_FORGE_CODEC_OK && n == 2, "the arm of tag 1");
    static const uint8_t two[] = {0x02, 0x10, 0x11, 0xEE};
    CHECK(crossing(p, COUNT(p), 5, two, sizeof two, &n) == SCE_FORGE_CODEC_OK && n == 3, "the arm of tag 2");
    static const uint8_t three[] = {0x03, 0x00};
    CHECK(crossing(p, COUNT(p), 5, three, sizeof three, &n) == SCE_FORGE_CODEC_UNDECLARED_ENUM_VALUE,
          "a tag no arm names");
}

static void a_list_until_the_frame_ends_refuses_an_entry_that_takes_no_byte(void) {
    static const uint64_t p[] = {END, LIST, 0, 0, END};
    size_t n = 0;
    static const uint8_t frame[] = {0x00};
    CHECK(crossing(p, COUNT(p), 1, frame, sizeof frame, &n) == SCE_FORGE_CODEC_TOO_MANY_ELEMENTS,
          "an entry that takes no byte never reaches the frame's end");
}

static void a_counted_list_of_empty_entries_ends_at_once(void) {
    /* WORD slot 0; LIST counted by slot 0 of the empty routine at 0. */
    static const uint64_t p[] = {END, WORD | ((uint64_t)1 << 32), LIST | ((uint64_t)1 << 24), 0, UINT64_MAX, END};
    size_t n = 0;
    static const uint8_t frame[] = {0xFF};
    CHECK(crossing(p, COUNT(p), 1, frame, sizeof frame, &n) == SCE_FORGE_CODEC_OK && n == 1,
          "255 entries that take no byte take none");
}

static void a_positional_head_is_picked_by_its_bits(void) {
    /* TAKE 2; PICK slot 0 from byte 1, bits 4..8; SKIP by it; END. */
    static const uint64_t p[] = {TAKE, 2,  PICK | ((uint64_t)1 << 32) | ((uint64_t)4 << 40), 1, 0x0F, SKIP, 0x0F,
                                 0,    END};
    size_t n = 0;
    static const uint8_t frame[] = {0x00, 0x20, 0xAA, 0xBB, 0xCC};
    CHECK(crossing(p, COUNT(p), 0, frame, sizeof frame, &n) == SCE_FORGE_CODEC_OK && n == 4,
          "the high bits of the second byte count two bytes");
}

static void the_bytes_crossed_are_the_body_and_nothing_after_it(void) {
    static const uint64_t p[] = {
        WORD | ((uint64_t)1 << 32),
        ZINT | ((uint64_t)1 << 8) | ((uint64_t)1 << 16),
        (uint64_t)1 << 8,
        1,
        SKIP | ((uint64_t)1 << 8) | ((uint64_t)1 << 16),
        (uint64_t)1 << 8,
        1,
        UINT64_MAX,
        0,
        END,
    };
    size_t n = 0;
    static const uint8_t frame[] = {0x01, 0x01, 0xAA, 0x42};
    CHECK(crossing(p, COUNT(p), 0, frame, sizeof frame, &n) == SCE_FORGE_CODEC_OK && n == 3,
          "the byte after the body is not crossed");
}

static void a_program_that_ends_early_ends_its_routine(void) {
    /* A TAKE whose count is past the program's last word reads 0 bytes. */
    static const uint64_t p[] = {TAKE};
    size_t n = 0;
    static const uint8_t frame[] = {0x01};
    CHECK(crossing(p, COUNT(p), 0, frame, sizeof frame, &n) == SCE_FORGE_CODEC_OK && n == 0,
          "a word past the program is 0");
}

static void a_body_past_the_array_is_refused_and_the_cursor_stays(void) {
    /* WORD into slot 0 from one byte; SKIP by slot 0, ungated; END. */
    static const uint64_t p[] = {WORD | ((uint64_t)1 << 32), SKIP, UINT64_MAX, 0, END};
    static const uint8_t frame[] = {0x02, 0xAA, 0xBB, 0x42};
    uint8_t held[3] = {0x11, 0x11, 0x11};
    size_t len = 99;
    sce_forge_cursor_t c = sce_forge_cursor_init(frame, sizeof frame);
    CHECK(sce_forge_cross_into(&c, p, COUNT(p), 0, held, 2, &len) == SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE,
          "three bytes are past an array of two");
    CHECK(c.pos == 0 && len == 99 && held[0] == 0x11, "a refused body moves nothing");
    CHECK(sce_forge_cross_into(&c, p, COUNT(p), 0, held, 3, &len) == SCE_FORGE_CODEC_OK, "three bytes fit three");
    CHECK(c.pos == 3 && len == 3 && held[0] == 0x02 && held[1] == 0xAA && held[2] == 0xBB,
          "the body is copied and the cursor is past it");
}

int main(void) {
    a_body_past_the_array_is_refused_and_the_cursor_stays();
    a_gated_length_is_read_where_its_gate_holds_and_skipped_where_not();
    a_length_past_the_frame_needs_more_bytes();
    a_zint_the_frame_ends_inside_needs_more_bytes();
    a_negative_length_is_out_of_range();
    a_flag_chain_ends_at_the_entry_whose_flag_is_clear();
    a_peeked_tag_names_the_arm_and_the_arm_reads_the_byte_again();
    a_list_until_the_frame_ends_refuses_an_entry_that_takes_no_byte();
    a_counted_list_of_empty_entries_ends_at_once();
    a_positional_head_is_picked_by_its_bits();
    the_bytes_crossed_are_the_body_and_nothing_after_it();
    a_program_that_ends_early_ends_its_routine();
    if (failures != 0) {
        fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    printf("cross_runtime_c: ok\n");
    return 0;
}
