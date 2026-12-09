/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * SCE Forge — frames read out of a stream by the length the framer's header
 * states (C11; docs/adr/0111, amendment of 2026-12-07).
 *
 * Mirrors `backends/rust/link-runtime/src/stream.rs`. A stream carries bytes,
 * not frames. A link that frames one by its framer's header writes no length
 * of its own: the header, a run of fields of fixed width, holds a field that
 * states the frame's length, the bytes after the header
 * (SCE_LINK_COUNTS_FOLLOWING) or the whole frame (SCE_LINK_COUNTS_FRAME). This
 * is a length field decoder's textbook shape, and sce_link_deframe_feed is its
 * reader: it takes the bytes a stream hands it in whatever pieces they come,
 * gathers each frame into the slot the instance receives into, and hands the
 * frame on whole.
 *
 * Three things end a frame's reading: the frame is whole (SCE_LINK_READ_FRAME,
 * the slot's bytes, valid for the call); its header states a length past the
 * slot (SCE_LINK_READ_OVERSIZE): the boundary is known, so its bytes are read
 * past without being stored and the next frame is read as any other; or its
 * header is refused, by the framer's judgment or because it states a frame
 * shorter than itself (SCE_LINK_READ_LOST): no boundary is known to read on
 * from, so the stream is lost and nothing more of it is read, until the
 * instance is closed. The judgment is asked once of each header, and what it
 * refused is handed on with the header (`refused`): a caller learns why the
 * stream was lost from what it is handed, and never judges the header again.
 *
 * What can lose the boundary is a fact of the document. A header no framer
 * judges is read with no judgment (`judge` NULL), and where its length also
 * counts what follows, every header states a frame: the reader then ends no
 * frame SCE_LINK_READ_LOST but where its caller breaks its contract. A slot
 * that cannot hold a header is the caller's to refuse before it takes a piece
 * of the stream: a piece taken and not read is lost with it.
 *
 * sce_link_deframe_step reads a piece up to the first of the three and answers
 * how much of the piece it read, for a receive path that may stop between two
 * frames (a link whose `<sce:backpressure>` is `block`, docs/adr/0111, D2):
 * a frame it handed on stays in the slot until the next call, and the rest of
 * the piece is the caller's to hand it again. sce_link_deframe_feed is the
 * steps of a whole piece. The Rust reader has the whole piece alone, since the
 * inbox a Rust machine's link is pumped into takes every event.
 *
 * The reader is one, whichever way its bytes come (docs/adr/0111, amendment of
 * 2026-12-08). It says what it asks its stream for next (sce_link_deframe_ask):
 * the bytes that end the header it is reading, then those that end the frame
 * the header states, so nothing it is given passes a frame's end; and it says
 * what the bytes it was given ended (sce_link_deframe_stored). A step is that
 * over a piece, copied into the slot; a world that writes where it is told is
 * asked for the same bytes and copies none.
 */

#ifndef SCE_C_FORGE_LINK_STREAM_H
#define SCE_C_FORGE_LINK_STREAM_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#ifdef __cplusplus
extern "C" {
#endif

/* What a framer's length field counts. */
typedef enum {
    /* The bytes that follow the header. */
    SCE_LINK_COUNTS_FOLLOWING = 0,
    /* The whole frame, the header among them. */
    SCE_LINK_COUNTS_FRAME = 1,
} sce_link_counts_t;

/* Where a framer's header states its frame's length: the header's bytes (at
 * least one), the length field's first byte within it, its bytes (one to
 * four) and byte order, and what it counts. */
typedef struct {
    size_t header;
    size_t offset;
    size_t width;
    bool big_endian;
    sce_link_counts_t counts;
} sce_link_header_length_t;

/* How the reading of one piece of a stream ended a frame. */
typedef enum {
    /* A whole frame: `bytes`/`len` in the slot, valid for the call. */
    SCE_LINK_READ_FRAME = 0,
    /* A frame whose header states `length` bytes, past the slot: `bytes`/`len`
     * its header. Its bytes are read past and not stored. */
    SCE_LINK_READ_OVERSIZE = 1,
    /* A header refused (`bytes`/`len`, empty where the slot holds no header):
     * the stream has no boundary to read on from. `refused` is the
     * judgment's refusal of it, or 0 where no judgment refused it: a header
     * that states a frame shorter than itself, of which the judgment is not
     * asked, or a slot that holds none. */
    SCE_LINK_READ_LOST = 2,
} sce_link_read_kind_t;

typedef struct {
    sce_link_read_kind_t kind;
    const uint8_t *bytes;
    size_t len;
    size_t length;
    /* Of a lost header the judgment refused, what the judgment answered,
     * never 0; 0 of every other end. */
    int refused;
} sce_link_read_t;

/* Judges a whole header that states a frame: 0 takes it, and any other value
 * is the framer's refusal of it, which the reader hands on with the header.
 * A reader handed none (NULL) judges no header, as for a framer that reads
 * past its header or whose decode of one refuses none. */
typedef int (*sce_link_judge_fn)(void *ctx, const uint8_t *header, size_t len);

/* Where a frame, an oversize frame or a lost header is handed. */
typedef void (*sce_link_read_fn)(void *ctx, const sce_link_read_t *read);

/* The reader of one stream's frames: how much of the frame being read the
 * slot holds, the frame's length once its header is read, how many bytes of
 * an oversize frame are still to be read past, and whether the stream is
 * lost. It holds no bytes: the slot does, which the caller lends each call. */
typedef struct {
    size_t held;
    size_t want;
    size_t skip;
    bool lost;
} sce_link_deframe_t;

/* A stream at the start of a frame. */
static inline void sce_link_deframe_init(sce_link_deframe_t *stream) {
    stream->held = 0u;
    stream->want = 0u;
    stream->skip = 0u;
    stream->lost = false;
}

/* The length of the frame `header` states into `*frame`, or false for a
 * header that states a frame shorter than itself, or that does not hold the
 * length field. A length past what a
 * `size_t` holds is SIZE_MAX, past any slot. */
static inline bool sce_link_frame_length(const sce_link_header_length_t *length, const uint8_t *header, size_t *frame) {
    uint64_t value = 0u;
    size_t stated;
    if (length->width > 8u || length->offset > length->header || length->width > length->header - length->offset) {
        return false;
    }
    for (size_t at = 0; at < length->width; ++at) {
        size_t index = length->big_endian ? at : length->width - 1u - at;
        value = (value << 8u) | (uint64_t)header[length->offset + index];
    }
    stated = value > (uint64_t)SIZE_MAX ? SIZE_MAX : (size_t)value;
    if (length->counts == SCE_LINK_COUNTS_FOLLOWING) {
        *frame = stated > SIZE_MAX - length->header ? SIZE_MAX : length->header + stated;
        return true;
    }
    if (stated < length->header) {
        return false;
    }
    *frame = stated;
    return true;
}

static inline void sce_link_deframe_lose(sce_link_deframe_t *stream) {
    stream->lost = true;
    stream->held = 0u;
    stream->want = 0u;
    stream->skip = 0u;
}

/* What a stream's reader asks its stream for next (sce_link_deframe_ask):
 * `len` bytes, at least one. With `skip` false they are the slot's bytes
 * `at .. at + len`, the rest of the header being read or the rest of the frame
 * its header states; with `skip` true they are bytes of an oversize frame,
 * stored nowhere. */
typedef struct {
    bool skip;
    size_t at;
    size_t len;
} sce_link_ask_t;

/* What the reader asks its stream for next: no more than these bytes are its
 * to take, so nothing it is given passes a frame's end. A lost stream is asked
 * for nothing, which its caller sees first (`stream->lost`). */
static inline sce_link_ask_t sce_link_deframe_ask(const sce_link_deframe_t *stream,
                                                  const sce_link_header_length_t *length) {
    sce_link_ask_t ask;
    size_t goal;
    if (stream->skip > 0u) {
        ask.skip = true;
        ask.at = 0u;
        ask.len = stream->skip;
        return ask;
    }
    goal = stream->held < length->header ? length->header : stream->want;
    ask.skip = false;
    ask.at = stream->held;
    ask.len = goal > stream->held ? goal - stream->held : 0u;
    return ask;
}

/* The reader was given `n` bytes of the oversize frame it reads past. */
static inline void sce_link_deframe_skipped(sce_link_deframe_t *stream, size_t n) {
    stream->skip = n < stream->skip ? stream->skip - n : 0u;
}

/* The reader was given the next `n` of the bytes it asked for, which are in
 * `slot` where it asked for them: true, and what they ended in `*read`, or
 * false while the header or the frame is not whole. `slot` is the room the
 * instance receives into, at least a header long, whose length `slot_len` is
 * the most a frame holds, and `judge` judges a header once it is whole and
 * states a frame, or none where it is NULL: what it refused is handed back in
 * `read->refused`. */
static inline bool sce_link_deframe_stored(sce_link_deframe_t *stream, const sce_link_header_length_t *length,
                                           const uint8_t *slot, size_t slot_len, size_t n, sce_link_judge_fn judge,
                                           void *ctx, sce_link_read_t *read) {
    size_t header = length->header;
    stream->held += n;
    read->refused = 0;
    if (stream->want == 0u) {
        size_t total = 0u;
        bool states;
        if (stream->held < header) {
            return false;
        }
        states = sce_link_frame_length(length, slot, &total);
        if (states && judge != NULL) {
            /* The judgment is asked once of a header that states a frame. */
            read->refused = judge(ctx, slot, header);
        }
        if (!states || read->refused != 0) {
            sce_link_deframe_lose(stream);
            read->kind = SCE_LINK_READ_LOST;
            read->bytes = slot;
            read->len = header;
            read->length = 0u;
            return true;
        }
        if (total > slot_len) {
            stream->held = 0u;
            stream->skip = total - header;
            read->kind = SCE_LINK_READ_OVERSIZE;
            read->bytes = slot;
            read->len = header;
            read->length = total;
            return true;
        }
        stream->want = total;
        if (total > header) {
            return false;
        }
    } else if (stream->held < stream->want) {
        return false;
    }
    read->kind = SCE_LINK_READ_FRAME;
    read->bytes = slot;
    read->len = stream->want;
    read->length = stream->want;
    stream->held = 0u;
    stream->want = 0u;
    return true;
}

/* Read `piece`, the next bytes of the stream, into `slot`, the room the
 * instance receives into, whose length is the most a frame holds, up to the
 * first thing handed to `each`: a whole frame, an oversize frame or a lost
 * header. `judge` judges each header once it is whole and states a frame, or
 * none where it is NULL. Returns how many bytes of the piece were read: all of
 * them where nothing was handed on, and at least one of a piece that holds
 * any, unless the stream is lost, of which nothing is read. A frame handed on
 * stays in the slot until the next call. */
static inline size_t sce_link_deframe_step(sce_link_deframe_t *stream, const sce_link_header_length_t *length,
                                           uint8_t *slot, size_t slot_len, const uint8_t *piece, size_t piece_len,
                                           sce_link_judge_fn judge, sce_link_read_fn each, void *ctx) {
    size_t header = length->header;
    size_t at = 0u;
    sce_link_read_t read;
    if (!stream->lost && (header == 0u || slot_len < header)) {
        /* No header fits the slot, so no boundary is ever read. */
        sce_link_deframe_lose(stream);
        read.kind = SCE_LINK_READ_LOST;
        read.bytes = slot;
        read.len = 0u;
        read.length = 0u;
        read.refused = 0;
        each(ctx, &read);
        return at;
    }
    while (at < piece_len && !stream->lost) {
        sce_link_ask_t ask = sce_link_deframe_ask(stream, length);
        size_t n = ask.len < piece_len - at ? ask.len : piece_len - at;
        if (ask.skip) {
            sce_link_deframe_skipped(stream, n);
            at += n;
            continue;
        }
        memcpy(slot + ask.at, piece + at, n);
        at += n;
        if (sce_link_deframe_stored(stream, length, slot, slot_len, n, judge, ctx, &read)) {
            each(ctx, &read);
            return at;
        }
    }
    return at;
}

/* Read `piece`, the next bytes of the stream, into `slot`, the room the
 * instance receives into, whose length is the most a frame holds. Each whole
 * frame, each oversize frame and a lost header are handed to `each`, in the
 * stream's order. `judge` judges each header once it is whole and states a
 * frame, or none where it is NULL. Nothing of a lost stream is read. */
static inline void sce_link_deframe_feed(sce_link_deframe_t *stream, const sce_link_header_length_t *length,
                                         uint8_t *slot, size_t slot_len, const uint8_t *piece, size_t piece_len,
                                         sce_link_judge_fn judge, sce_link_read_fn each, void *ctx) {
    size_t at = sce_link_deframe_step(stream, length, slot, slot_len, piece, piece_len, judge, each, ctx);
    while (at < piece_len && !stream->lost) {
        at += sce_link_deframe_step(stream, length, slot, slot_len, piece + at, piece_len - at, judge, each, ctx);
    }
}

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* SCE_C_FORGE_LINK_STREAM_H */
