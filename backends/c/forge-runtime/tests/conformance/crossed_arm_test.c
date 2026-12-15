/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * An arm a build without its feature crosses (docs/adr/0072, amendment of
 * 2026-12-15), the C11 codec of
 * backends/rust/forge-conformance/fixtures/codec_crossed_request.scxml compiled
 * and run in both builds: as it is, and with -DSCE_FEATURE_CROSSED_ARM=0.
 *
 * The request peeks the low five bits of the next byte: 0x01 to the put arm
 * every build reads, 0x03 to the query arm, its default, and any other tag to
 * its catch-all, whose body is the query too. Where the build crosses them, a
 * frame of the query or of the catch-all is read past by its framing alone,
 * held as its tag and its bytes, and written back as it was read; the header
 * of the query and of every codec only it imports is not included at all.
 */

#include "codec_crossed_request.h"

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

/* The size statement of section G: a build that crosses the query compiles
 * none of its code, nor of the codecs only it imports. */
#if !SCE_FEATURE_CROSSED_ARM
#if defined(SCE_C_GENERATED_CODEC_CROSSED_QUERY_H) || defined(SCE_C_GENERATED_CODEC_ZENOH_EXT_ENTRY_H)
#error "a build that crosses the query includes the query's code"
#endif
#endif

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* A query: its header (tag 0x03, P and Z set), a length of two and its two
 * bytes, then two extension entries, a ZInt one whose Z says another follows
 * and a ZBuf one of two bytes whose Z is clear. */
static const uint8_t QUERY[] = {0xC3, 0x02, 0x61, 0x62, 0xB1, 0x2A, 0x52, 0x02, 0xAB, 0xCD};

/* A put: its header (tag 0x01), a length of two and its two bytes. */
static const uint8_t PUT[] = {0x01, 0x02, 0xAA, 0xBB};

/* A frame of the catch-all: its header (tag 0x05, which no arm names, and C
 * set), then the byte C gates. */
static const uint8_t OTHER[] = {0x25, 0x07};

/* Whether `value` encodes to the `len` bytes at `frame`. */
static int writes(const codec_crossed_request_t *value, const uint8_t *frame, size_t len) {
    uint8_t out[64];
    size_t n = 0;
    if (codec_crossed_request_encode_to_buf(value, out, sizeof out, &n) != SCE_FORGE_CODEC_OK) {
        return 0;
    }
    return n == len && memcmp(out, frame, len) == 0;
}

#if !SCE_FEATURE_CROSSED_ARM
/* Where the build crosses the arm of `value`, whether it holds `tag` and the
 * `len` bytes at `frame`. */
static int crossed_as(const codec_crossed_request_t *value, uint8_t tag, const uint8_t *frame, size_t len) {
    return value->body.kind == CODEC_CROSSED_REQUEST_BODY_KIND_CROSSED && value->body.arm.crossed.tag == tag &&
           value->body.arm.crossed.len == len && memcmp(value->body.arm.crossed.bytes, frame, len) == 0;
}
#endif

/* A batch of a query and a put is read one frame at a time in each build: the
 * put is read whole after the query, whose bytes are the query's ten where
 * the build crosses it. */
static void a_batch_reads_the_put_after_the_query(void) {
    uint8_t batch[sizeof QUERY + sizeof PUT];
    memcpy(batch, QUERY, sizeof QUERY);
    memcpy(batch + sizeof QUERY, PUT, sizeof PUT);
    sce_forge_cursor_t c = sce_forge_cursor_init(batch, sizeof batch);
    codec_crossed_request_t first;
    CHECK(codec_crossed_request_decode(&c, &first) == SCE_FORGE_CODEC_OK, "the query decodes");
    CHECK(c.pos == sizeof QUERY, "the query's ten bytes are read and no more");
#if SCE_FEATURE_CROSSED_ARM
    CHECK(first.body.kind == CODEC_CROSSED_REQUEST_BODY_KIND_CODEC_CROSSED_QUERY, "the query is read as the query");
#else
    CHECK(crossed_as(&first, 0x03, QUERY, sizeof QUERY), "the query is held as its tag and its bytes");
#endif
    codec_crossed_request_t second;
    CHECK(codec_crossed_request_decode(&c, &second) == SCE_FORGE_CODEC_OK, "the put decodes");
    CHECK(second.body.kind == CODEC_CROSSED_REQUEST_BODY_KIND_CODEC_CROSSED_PUT, "the put is read as the put");
    CHECK(c.pos == sizeof batch, "the batch is read whole");
    CHECK(writes(&second, PUT, sizeof PUT), "the put is written back");
}

/* Each frame decodes, and the decoded value writes the frame back byte for
 * byte, in each build: a crossed arm is written as the bytes it was read as. */
static void every_frame_is_written_back_as_it_was_read(void) {
    const uint8_t *frames[] = {QUERY, PUT, OTHER};
    const size_t lens[] = {sizeof QUERY, sizeof PUT, sizeof OTHER};
    for (size_t k = 0; k < 3; ++k) {
        sce_forge_cursor_t c = sce_forge_cursor_init(frames[k], lens[k]);
        codec_crossed_request_t value;
        CHECK(codec_crossed_request_decode(&c, &value) == SCE_FORGE_CODEC_OK, "the frame decodes");
        CHECK(c.pos == lens[k], "the frame is read whole");
        CHECK(writes(&value, frames[k], lens[k]), "the frame is written back as it was read");
    }
}

/* A frame of the catch-all is the catch-all's where the build reads it, and
 * crossed with the tag the frame names where it crosses it. */
static void the_catch_alls_frame_is_read_or_crossed(void) {
    sce_forge_cursor_t c = sce_forge_cursor_init(OTHER, sizeof OTHER);
    codec_crossed_request_t value;
    CHECK(codec_crossed_request_decode(&c, &value) == SCE_FORGE_CODEC_OK, "the frame decodes");
#if SCE_FEATURE_CROSSED_ARM
    CHECK(value.body.kind == CODEC_CROSSED_REQUEST_BODY_KIND_DEFAULT && value.body.default_tag == 0x05,
          "tag 0x05 reaches the catch-all");
#else
    CHECK(crossed_as(&value, 0x05, OTHER, sizeof OTHER), "tag 0x05 is crossed with its tag");
#endif
}

/* A query cut short is refused as a frame shorter than it says, in each
 * build: the crossing reads the body by the same framing the full read does.
 * Where the build crosses it, the cursor stays where the frame starts, as the
 * crossing reads a copy of it. */
static void a_query_cut_short_is_refused_in_each_build(void) {
    /* P set, a length of five, two bytes. */
    static const uint8_t short_parameters[] = {0x43, 0x05, 0x61, 0x62};
    /* Z set, a ZInt entry whose value is missing. */
    static const uint8_t short_chain[] = {0x83, 0xB1};
    /* Z set, a unit entry whose Z says another follows, and none does. */
    static const uint8_t unended_chain[] = {0x83, 0x80};
    const uint8_t *frames[] = {short_parameters, short_chain, unended_chain};
    const size_t lens[] = {sizeof short_parameters, sizeof short_chain, sizeof unended_chain};
    for (size_t k = 0; k < 3; ++k) {
        sce_forge_cursor_t c = sce_forge_cursor_init(frames[k], lens[k]);
        codec_crossed_request_t value;
        CHECK(codec_crossed_request_decode(&c, &value) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
              "a query cut short needs more bytes");
#if !SCE_FEATURE_CROSSED_ARM
        CHECK(c.pos == 0, "a refused crossing reads nothing of the frame");
#endif
    }
}

/* The value made by default starts at the query, the arm the document marks
 * as its default, in each build: where the build crosses it, as the least
 * frame of the query, its header alone. */
static void the_value_made_by_default_starts_at_the_query(void) {
    const codec_crossed_request_t value = CODEC_CROSSED_REQUEST_DEFAULT_INIT;
    static const uint8_t least[] = {0x03};
    CHECK(writes(&value, least, sizeof least), "the default writes the query's header alone");
#if !SCE_FEATURE_CROSSED_ARM
    CHECK(crossed_as(&value, 0x03, least, sizeof least), "the default holds the least frame of the query");
#endif
}

/* A crossed arm past the bytes a crossing reads is no value of the codec,
 * and its encode refuses it before the first byte. */
static void a_crossed_arm_past_its_bound_is_refused(void) {
    codec_crossed_request_t value;
    memset(&value, 0, sizeof value);
    value.body.kind = CODEC_CROSSED_REQUEST_BODY_KIND_CROSSED;
    value.body.arm.crossed.tag = 0x03;
    value.body.arm.crossed.len = (size_t)CODEC_CROSSED_REQUEST_CROSSED_MAX + 1u;
    uint8_t out[8];
    size_t n = 0;
    CHECK(codec_crossed_request_encode_to_buf(&value, out, sizeof out, &n) == SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE,
          "a crossed arm past its bound is refused");
    CHECK(n == 0, "nothing is written of it");
}

/* What the dispatch handed the visitor. */
typedef struct {
    int put;
    int query;
    int other;
    int crossed;
    uint8_t tag;
    size_t len;
} handed_t;

static sce_forge_codec_status_t on_put(void *ctx, const codec_crossed_put_t *body) {
    (void)body;
    ((handed_t *)ctx)->put += 1;
    return SCE_FORGE_CODEC_OK;
}

#if SCE_FEATURE_CROSSED_ARM
static sce_forge_codec_status_t on_query(void *ctx, const codec_crossed_query_t *body) {
    (void)body;
    ((handed_t *)ctx)->query += 1;
    return SCE_FORGE_CODEC_OK;
}

static sce_forge_codec_status_t on_other(void *ctx, uint8_t tag, const codec_crossed_query_t *body) {
    (void)body;
    ((handed_t *)ctx)->other += 1;
    ((handed_t *)ctx)->tag = tag;
    return SCE_FORGE_CODEC_OK;
}
#endif

static sce_forge_codec_status_t on_crossed(void *ctx, const codec_crossed_request_crossed_t *arm) {
    handed_t *handed = (handed_t *)ctx;
    handed->crossed += 1;
    handed->tag = arm->tag;
    handed->len = arm->len;
    return SCE_FORGE_CODEC_OK;
}

/* The read of a frame as its dispatch (docs/adr/0202): a frame of the query is
 * handed to the query's function where the build reads it, and to `crossed`,
 * as its tag and its bytes, where it crosses it. */
static void the_query_is_handed_to_its_function_or_to_crossed(void) {
    codec_crossed_request_visitor_t visitor;
    memset(&visitor, 0, sizeof visitor);
    visitor.visit_codec_crossed_put = on_put;
#if SCE_FEATURE_CROSSED_ARM
    visitor.visit_codec_crossed_query = on_query;
    visitor.other = on_other;
#endif
    visitor.crossed = on_crossed;
    uint8_t batch[sizeof QUERY + sizeof PUT];
    memcpy(batch, QUERY, sizeof QUERY);
    memcpy(batch + sizeof QUERY, PUT, sizeof PUT);
    sce_forge_cursor_t c = sce_forge_cursor_init(batch, sizeof batch);
    handed_t handed;
    memset(&handed, 0, sizeof handed);
    CHECK(codec_crossed_request_dispatch(&c, &visitor, &handed) == SCE_FORGE_CODEC_OK, "the query is dispatched");
#if SCE_FEATURE_CROSSED_ARM
    CHECK(handed.query == 1 && handed.crossed == 0, "the query is handed to its function");
#else
    CHECK(handed.crossed == 1 && handed.tag == 0x03 && handed.len == sizeof QUERY,
          "the query is handed to crossed as its tag and its bytes");
#endif
    CHECK(c.pos == sizeof QUERY, "the cursor is past the query");
    CHECK(codec_crossed_request_dispatch(&c, &visitor, &handed) == SCE_FORGE_CODEC_OK, "the put is dispatched");
    CHECK(handed.put == 1 && c.pos == sizeof batch, "the put is handed to its function");
    sce_forge_cursor_t o = sce_forge_cursor_init(OTHER, sizeof OTHER);
    memset(&handed, 0, sizeof handed);
    CHECK(codec_crossed_request_dispatch(&o, &visitor, &handed) == SCE_FORGE_CODEC_OK, "the catch-all is dispatched");
#if SCE_FEATURE_CROSSED_ARM
    CHECK(handed.other == 1 && handed.tag == 0x05, "tag 0x05 is handed to other");
#else
    CHECK(handed.crossed == 1 && handed.tag == 0x05 && handed.len == sizeof OTHER, "tag 0x05 is handed to crossed");
#endif
}

int main(void) {
    a_batch_reads_the_put_after_the_query();
    every_frame_is_written_back_as_it_was_read();
    the_catch_alls_frame_is_read_or_crossed();
    a_query_cut_short_is_refused_in_each_build();
    the_value_made_by_default_starts_at_the_query();
    a_crossed_arm_past_its_bound_is_refused();
    the_query_is_handed_to_its_function_or_to_crossed();
    if (failures != 0) {
        fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
#if SCE_FEATURE_CROSSED_ARM
    printf("crossed_arm_c (crossed-arm on): ok\n");
#else
    printf("crossed_arm_c (crossed-arm off): ok\n");
#endif
    return 0;
}
