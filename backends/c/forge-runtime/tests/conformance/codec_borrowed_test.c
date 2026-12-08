/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * A generated codec whose layout is fixed but for a last byte string has a decode
 * that borrows (docs/adr/0111, amendment of 2026-12-08, "a C11 decode lends the
 * byte string it reads"): <codec>_decode_borrowed reads the frame <codec>_decode
 * reads into a <codec>_borrowed_t, whose byte string is a view of the bytes where
 * the cursor read them and no array.
 * Each case hands one frame to both decodes and holds the two to each other: the
 * same status, the cursor moved by the same bytes, the same numbers, and a view of
 * the frame's own bytes where the owning value holds a copy of them. The shapes are
 * the two the positional decode has: a tail (codec_tail) and a payload whose length
 * a field before it states (codec_length_ref).
 */

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "codec_length_ref.h"
#include "codec_tail.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* A tail is lent where it lies in the frame: the view's bytes are the frame's, so a
 * byte written to the frame afterwards is the byte the view reads, and the owning
 * value's copy is as it was. */
static void a_tail_is_lent_where_the_cursor_read_it(void) {
    uint8_t frame[] = {7, 1, 0xAA, 0xBB, 0xCC};
    static codec_tail_t owned;
    codec_tail_borrowed_t lent;
    sce_forge_cursor_t owning = sce_forge_cursor_init(frame, sizeof frame);
    sce_forge_cursor_t lending = sce_forge_cursor_init(frame, sizeof frame);

    memset(&lent, 0, sizeof lent);
    CHECK(codec_tail_decode(&owning, &owned) == SCE_FORGE_CODEC_OK, "the owning decode reads the frame");
    CHECK(codec_tail_decode_borrowed(&lending, &lent) == SCE_FORGE_CODEC_OK, "the decode that borrows reads it too");
    CHECK(sce_forge_cursor_remaining(&owning) == 0, "the owning decode consumes the frame");
    CHECK(sce_forge_cursor_remaining(&lending) == 0, "the decode that borrows consumes the same bytes");
    CHECK(lent.msg_id == 7 && lent.msg_id == owned.msg_id, "the first number is the same");
    CHECK(lent.status == 1 && lent.status == owned.status, "the second number is the same");
    CHECK(lent.payload.len == 3 && lent.payload.len == owned.payload_len, "the tail is as long in both");
    CHECK(lent.payload.data == frame + 2, "the view is of the frame's own bytes");
    CHECK(memcmp(lent.payload.data, owned.payload, 3) == 0, "the bytes are the same");

    frame[2] = 0x55;
    CHECK(lent.payload.data[0] == 0x55, "the view reads the frame, not a copy of it");
    CHECK(owned.payload[0] == 0xAA, "the owning value holds its own copy");
}

/* A frame that ends at its fixed fields has a tail of no bytes, in both. */
static void an_empty_tail_is_a_view_of_no_bytes(void) {
    const uint8_t frame[] = {9, 0};
    static codec_tail_t owned;
    codec_tail_borrowed_t lent;
    sce_forge_cursor_t owning = sce_forge_cursor_init(frame, sizeof frame);
    sce_forge_cursor_t lending = sce_forge_cursor_init(frame, sizeof frame);

    memset(&lent, 0, sizeof lent);
    CHECK(codec_tail_decode(&owning, &owned) == SCE_FORGE_CODEC_OK, "the owning decode reads a frame with no tail");
    CHECK(codec_tail_decode_borrowed(&lending, &lent) == SCE_FORGE_CODEC_OK, "the decode that borrows reads it too");
    CHECK(owned.payload_len == 0 && lent.payload.len == 0, "the tail has no bytes in either");
    CHECK(lent.msg_id == 9 && lent.status == 0, "the numbers before it are read");
    CHECK(sce_forge_cursor_remaining(&lending) == 0, "the frame is consumed");
}

/* The frame's own rules refuse a frame alike: a tail above its bound, and a frame
 * shorter than its fixed fields, each with the status the owning decode gives and
 * the cursor where it was. */
static void a_tail_the_frame_s_rules_refuse_is_refused_alike(void) {
    uint8_t above[2 + 33];
    const uint8_t brief[] = {7};
    static codec_tail_t owned;
    codec_tail_borrowed_t lent;

    memset(&lent, 0, sizeof lent);
    memset(above, 0x42, sizeof above);
    {
        sce_forge_cursor_t owning = sce_forge_cursor_init(above, sizeof above);
        sce_forge_cursor_t lending = sce_forge_cursor_init(above, sizeof above);
        CHECK(codec_tail_decode(&owning, &owned) == SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE,
              "the owning decode refuses a tail above its bound");
        CHECK(codec_tail_decode_borrowed(&lending, &lent) == SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE,
              "the decode that borrows refuses it with the same status");
        CHECK(sce_forge_cursor_remaining(&lending) == sizeof above, "a refused frame leaves the cursor where it was");
    }
    {
        sce_forge_cursor_t owning = sce_forge_cursor_init(brief, sizeof brief);
        sce_forge_cursor_t lending = sce_forge_cursor_init(brief, sizeof brief);
        CHECK(codec_tail_decode(&owning, &owned) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
              "the owning decode asks for more of a frame shorter than its fixed fields");
        CHECK(codec_tail_decode_borrowed(&lending, &lent) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
              "the decode that borrows asks for more too");
        CHECK(sce_forge_cursor_remaining(&lending) == sizeof brief, "and leaves the cursor where it was");
    }
}

/* A payload whose length a field before it states is lent for that length alone:
 * the cursor stops at the byte after it, which is the next frame's, in both. The
 * length is no member of either value: the encode derives it (docs/adr/0081 §3). */
static void a_counted_payload_is_lent_for_the_length_the_frame_states(void) {
    const uint8_t frames[] = {3, 2, 0x10, 0x20, 0x99};
    static codec_length_ref_t owned;
    codec_length_ref_borrowed_t lent;
    sce_forge_cursor_t owning = sce_forge_cursor_init(frames, sizeof frames);
    sce_forge_cursor_t lending = sce_forge_cursor_init(frames, sizeof frames);

    memset(&lent, 0, sizeof lent);
    CHECK(codec_length_ref_decode(&owning, &owned) == SCE_FORGE_CODEC_OK, "the owning decode reads the frame");
    CHECK(codec_length_ref_decode_borrowed(&lending, &lent) == SCE_FORGE_CODEC_OK,
          "the decode that borrows reads it too");
    CHECK(sce_forge_cursor_remaining(&owning) == 1, "the owning decode stops at the next frame");
    CHECK(sce_forge_cursor_remaining(&lending) == 1, "the decode that borrows stops there too");
    CHECK(lent.msg_id == 3 && lent.msg_id == owned.msg_id, "the number is the same");
    CHECK(lent.payload.len == 2 && lent.payload.len == owned.payload_len, "the payload is as long in both");
    CHECK(lent.payload.data == frames + 2, "the view is of the frame's own bytes");
    CHECK(memcmp(lent.payload.data, owned.payload, 2) == 0, "the bytes are the same");
}

/* A length the frame does not hold, and a length above the payload's bound, are
 * refused alike, the cursor where it was. */
static void a_counted_payload_the_frame_s_rules_refuse_is_refused_alike(void) {
    const uint8_t cut[] = {3, 4, 0x10};
    const uint8_t above[] = {3, 33};
    static codec_length_ref_t owned;
    codec_length_ref_borrowed_t lent;

    memset(&lent, 0, sizeof lent);
    {
        sce_forge_cursor_t owning = sce_forge_cursor_init(cut, sizeof cut);
        sce_forge_cursor_t lending = sce_forge_cursor_init(cut, sizeof cut);
        CHECK(codec_length_ref_decode(&owning, &owned) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
              "the owning decode asks for the bytes the length states");
        CHECK(codec_length_ref_decode_borrowed(&lending, &lent) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
              "the decode that borrows asks for them too");
        CHECK(sce_forge_cursor_remaining(&lending) == sizeof cut, "and leaves the cursor where it was");
    }
    {
        sce_forge_cursor_t owning = sce_forge_cursor_init(above, sizeof above);
        sce_forge_cursor_t lending = sce_forge_cursor_init(above, sizeof above);
        CHECK(codec_length_ref_decode(&owning, &owned) == SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE,
              "the owning decode refuses a length above the bound");
        CHECK(codec_length_ref_decode_borrowed(&lending, &lent) == SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE,
              "the decode that borrows refuses it with the same status");
        CHECK(sce_forge_cursor_remaining(&lending) == sizeof above, "and leaves the cursor where it was");
    }
}

int main(void) {
    a_tail_is_lent_where_the_cursor_read_it();
    an_empty_tail_is_a_view_of_no_bytes();
    a_tail_the_frame_s_rules_refuse_is_refused_alike();
    a_counted_payload_is_lent_for_the_length_the_frame_states();
    a_counted_payload_the_frame_s_rules_refuse_is_refused_alike();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    return 0;
}
