/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The reader of a stream's frames (sce/c/forge/link_stream.h; docs/adr/0111,
 * amendments of 2026-12-07 and 2026-12-08): asked what it asks its stream for
 * and told what it was given, as the tests of
 * backends/rust/link-runtime/src/stream.rs ask the Rust reader, and a piece
 * read through it a step at a time.
 */

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "sce/c/forge/link_stream.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The consumer's header: eight bytes, the payload's length a big-endian
   32-bit number at byte 4, counting what follows. */
static const sce_link_header_length_t HEADER = {8u, 4u, 4u, true, SCE_LINK_COUNTS_FOLLOWING};

/* A frame of the consumer's protocol into `out`: version, its inverse, the
   type, the payload's length, the payload. Returns its length. */
static size_t frame(uint8_t *out, uint16_t kind, const uint8_t *payload, uint32_t len) {
    out[0] = 0x5au;
    out[1] = 0xa5u;
    out[2] = (uint8_t)(kind >> 8u);
    out[3] = (uint8_t)(kind & 0xffu);
    out[4] = (uint8_t)(len >> 24u);
    out[5] = (uint8_t)((len >> 16u) & 0xffu);
    out[6] = (uint8_t)((len >> 8u) & 0xffu);
    out[7] = (uint8_t)(len & 0xffu);
    if (len > 0u) {
        memcpy(out + 8, payload, len);
    }
    return 8u + (size_t)len;
}

/* The framer's judgment of a header: every type but 9, which it refuses by
   its type. */
static int judge(void *ctx, const uint8_t *header, size_t len) {
    (void)ctx;
    (void)len;
    return header[3] == 9u ? 9 : 0;
}

static sce_link_read_t no_read(void) {
    sce_link_read_t read;
    read.kind = SCE_LINK_READ_LOST;
    read.bytes = NULL;
    read.len = 0u;
    read.length = 0u;
    read.refused = 0;
    return read;
}

/* The reader asks for the rest of a header, then for the rest of the frame the
   header states, and for no byte past it: what it is given ends nothing until
   the frame is whole. */
static void test_a_reader_asks_for_a_header_then_for_the_frame_it_states(void) {
    static const uint8_t payload[6] = {0x0au, 0x0bu, 0x0cu, 0x0du, 0x0eu, 0x0fu};
    uint8_t one[14];
    uint8_t empty[8];
    uint8_t slot[64];
    sce_link_deframe_t stream;
    sce_link_read_t read = no_read();
    sce_link_ask_t ask;
    size_t len = frame(one, 2u, payload, 6u);
    sce_link_deframe_init(&stream);

    ask = sce_link_deframe_ask(&stream, &HEADER);
    CHECK(!ask.skip && ask.at == 0u && ask.len == 8u, "a reader at a frame's start asks for its header");
    memcpy(slot, one, 3u);
    CHECK(!sce_link_deframe_stored(&stream, &HEADER, slot, sizeof slot, 3u, judge, NULL, &read),
          "a part of a header ends nothing");
    ask = sce_link_deframe_ask(&stream, &HEADER);
    CHECK(!ask.skip && ask.at == 3u && ask.len == 5u, "it asks for the rest of the header");
    memcpy(slot + 3, one + 3, 5u);
    CHECK(!sce_link_deframe_stored(&stream, &HEADER, slot, sizeof slot, 5u, judge, NULL, &read),
          "a whole header of a frame with a payload ends nothing");
    ask = sce_link_deframe_ask(&stream, &HEADER);
    CHECK(!ask.skip && ask.at == 8u && ask.len == 6u, "it asks for the payload the header states");
    memcpy(slot + 8, one + 8, 4u);
    CHECK(!sce_link_deframe_stored(&stream, &HEADER, slot, sizeof slot, 4u, judge, NULL, &read),
          "a part of the payload ends nothing");
    ask = sce_link_deframe_ask(&stream, &HEADER);
    CHECK(!ask.skip && ask.at == 12u && ask.len == 2u, "it asks for the rest of the payload");
    memcpy(slot + 12, one + 12, 2u);
    CHECK(sce_link_deframe_stored(&stream, &HEADER, slot, sizeof slot, 2u, judge, NULL, &read),
          "the last bytes of the frame end it");
    CHECK(read.kind == SCE_LINK_READ_FRAME && read.bytes == slot && read.len == len && read.length == len,
          "as a whole frame in the slot");
    CHECK(memcmp(slot, one, len) == 0, "which holds the frame's bytes");

    ask = sce_link_deframe_ask(&stream, &HEADER);
    CHECK(!ask.skip && ask.at == 0u && ask.len == 8u, "it asks for the next frame's header");
    (void)frame(empty, 1u, NULL, 0u);
    memcpy(slot, empty, 8u);
    CHECK(sce_link_deframe_stored(&stream, &HEADER, slot, sizeof slot, 8u, judge, NULL, &read),
          "a frame of no payload is whole with its header");
    CHECK(read.kind == SCE_LINK_READ_FRAME && read.len == 8u, "and is its header");
}

/* The reader asks for the bytes of an oversize frame to read past them, as
   many as are left of it, and then for the next header. */
static void test_a_reader_asks_for_what_is_left_of_an_oversize_frame(void) {
    uint8_t payload[40];
    uint8_t big[48];
    uint8_t slot[16];
    sce_link_deframe_t stream;
    sce_link_read_t read = no_read();
    sce_link_ask_t ask;
    memset(payload, 0x77, sizeof payload);
    (void)frame(big, 2u, payload, 40u);
    sce_link_deframe_init(&stream);

    memcpy(slot, big, 8u);
    CHECK(sce_link_deframe_stored(&stream, &HEADER, slot, sizeof slot, 8u, judge, NULL, &read),
          "a header that states a frame past the slot ends the frame");
    CHECK(read.kind == SCE_LINK_READ_OVERSIZE && read.bytes == slot && read.len == 8u && read.length == 48u,
          "as oversize, with its header and the length it states");
    ask = sce_link_deframe_ask(&stream, &HEADER);
    CHECK(ask.skip && ask.len == 40u, "the reader asks for the frame's payload, to read past it");
    sce_link_deframe_skipped(&stream, 15u);
    ask = sce_link_deframe_ask(&stream, &HEADER);
    CHECK(ask.skip && ask.len == 25u, "and for what is left of it");
    sce_link_deframe_skipped(&stream, 25u);
    ask = sce_link_deframe_ask(&stream, &HEADER);
    CHECK(!ask.skip && ask.at == 0u && ask.len == 8u, "then for the next header");
    CHECK(!stream.lost, "an oversize frame keeps the boundary");
}

/* A header the framer refuses ends the reading of the stream, and is handed
   back with the judgment's refusal. */
static void test_a_reader_given_a_refused_header_is_lost(void) {
    static const uint8_t payload[1] = {1u};
    uint8_t bad[9];
    uint8_t slot[16];
    sce_link_deframe_t stream;
    sce_link_read_t read = no_read();
    (void)frame(bad, 9u, payload, 1u);
    sce_link_deframe_init(&stream);
    memcpy(slot, bad, 8u);
    read.kind = SCE_LINK_READ_FRAME;
    CHECK(sce_link_deframe_stored(&stream, &HEADER, slot, sizeof slot, 8u, judge, NULL, &read),
          "a refused header ends the reading");
    CHECK(read.kind == SCE_LINK_READ_LOST && read.bytes == slot && read.len == 8u, "as a lost stream, with the header");
    CHECK(read.refused == 9, "and the judgment's refusal of it");
    CHECK(stream.lost && stream.held == 0u, "and the reader holds nothing more");
}

/* What a reading judged and ended: how many headers were judged, how many
   frames were whole, and the refusal a lost header was handed on with. */
typedef struct {
    size_t judged;
    size_t frames;
    int refused;
} judging_t;

/* `judge`, counted. */
static int counted_judge(void *ctx, const uint8_t *header, size_t len) {
    judging_t *judging = (judging_t *)ctx;
    ++judging->judged;
    return judge(NULL, header, len);
}

static void judging_read(void *ctx, const sce_link_read_t *read) {
    judging_t *judging = (judging_t *)ctx;
    if (read->kind == SCE_LINK_READ_FRAME) {
        ++judging->frames;
    } else if (read->kind == SCE_LINK_READ_LOST) {
        judging->refused = read->refused;
    }
}

/* The judgment is asked once of each header, in whatever pieces the header
   comes, and a header it refuses is handed on with the refusal: what lost the
   stream is known with no second judgment. Red if a header is judged again,
   or the refusal handed on is not the judgment's. */
static void test_each_header_is_judged_once_and_its_refusal_handed_on(void) {
    static const uint8_t seven[1] = {7u};
    static const uint8_t one[1] = {1u};
    uint8_t bytes[18];
    uint8_t slot[32];
    sce_link_deframe_t stream;
    judging_t judging = {0u, 0u, 0};
    size_t total = 0u;
    total += frame(bytes + total, 2u, seven, 1u);
    total += frame(bytes + total, 9u, one, 1u);
    sce_link_deframe_init(&stream);

    for (size_t at = 0u; at < total; at += 3u) {
        size_t len = total - at < 3u ? total - at : 3u;
        sce_link_deframe_feed(&stream, &HEADER, slot, sizeof slot, bytes + at, len, counted_judge, judging_read,
                              &judging);
    }
    CHECK(judging.judged == 2u, "each header is judged once, the header in three pieces");
    CHECK(judging.frames == 1u && judging.refused == 9, "and the refused one is handed on with the refusal");
    CHECK(stream.lost, "which loses the stream");
}

/* A length that counts the frame and states less than the header loses the
   stream before the judgment is asked, so no refusal comes with it. */
static void test_a_length_short_of_its_header_is_lost_unjudged(void) {
    static const sce_link_header_length_t TOTAL = {4u, 2u, 2u, false, SCE_LINK_COUNTS_FRAME};
    static const uint8_t short_frame[4] = {0xabu, 0xcdu, 3u, 0u};
    uint8_t slot[16];
    sce_link_deframe_t stream;
    judging_t judging = {0u, 0u, 0};
    sce_link_read_t read = no_read();
    sce_link_deframe_init(&stream);
    memcpy(slot, short_frame, sizeof short_frame);
    read.refused = -1;
    CHECK(sce_link_deframe_stored(&stream, &TOTAL, slot, sizeof slot, 4u, counted_judge, &judging, &read),
          "a length short of its header ends the reading");
    CHECK(read.kind == SCE_LINK_READ_LOST && read.refused == 0 && judging.judged == 0u,
          "as a lost stream, unjudged and with no refusal");
}

typedef struct {
    size_t frames;
    size_t bytes;
} seen_t;

static void count(void *ctx, const sce_link_read_t *read) {
    seen_t *seen = (seen_t *)ctx;
    if (read->kind == SCE_LINK_READ_FRAME) {
        ++seen->frames;
        seen->bytes += read->len;
    }
}

static int every_header(void *ctx, const uint8_t *header, size_t len) {
    (void)ctx;
    (void)header;
    (void)len;
    return 0;
}

/* A piece is read a step at a time, each step up to the frame it ends, and a
   frame split across two pieces is whole in the second. */
static void test_a_piece_is_read_by_what_the_reader_asks_for(void) {
    static const uint8_t three[3] = {1u, 2u, 3u};
    static const uint8_t two[2] = {4u, 5u};
    uint8_t bytes[64];
    uint8_t slot[64];
    sce_link_deframe_t stream;
    seen_t seen = {0u, 0u};
    size_t total = 0u;
    size_t at;
    total += frame(bytes + total, 1u, NULL, 0u);
    total += frame(bytes + total, 2u, three, 3u);
    total += frame(bytes + total, 2u, two, 2u);
    sce_link_deframe_init(&stream);

    at = sce_link_deframe_step(&stream, &HEADER, slot, sizeof slot, bytes, 13u, every_header, count, &seen);
    CHECK(at == 8u && seen.frames == 1u, "a step reads up to the first frame's end");
    at += sce_link_deframe_step(&stream, &HEADER, slot, sizeof slot, bytes + at, 13u - at, every_header, count, &seen);
    CHECK(at == 13u && seen.frames == 1u && stream.held == 5u, "the next reads the part of a frame the piece holds");
    sce_link_deframe_feed(&stream, &HEADER, slot, sizeof slot, bytes + 13, total - 13u, every_header, count, &seen);
    CHECK(seen.frames == 3u && seen.bytes == total, "and the second piece ends that frame and the one after it");
    CHECK(stream.held == 0u && !stream.lost, "leaving the reader at a frame's start");
}

int main(void) {
    test_a_reader_asks_for_a_header_then_for_the_frame_it_states();
    test_a_reader_asks_for_what_is_left_of_an_oversize_frame();
    test_a_reader_given_a_refused_header_is_lost();
    test_each_header_is_judged_once_and_its_refusal_handed_on();
    test_a_length_short_of_its_header_is_lost_unjudged();
    test_a_piece_is_read_by_what_the_reader_asks_for();
    if (failures != 0) {
        fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    puts("link_stream_c: all passed");
    return 0;
}
