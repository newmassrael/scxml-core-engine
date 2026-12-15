/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * SCE Forge — the crossing read (C11): a frame of a variant's arm that a build
 * leaves out, read past by its framing alone (docs/adr/0072, amendment of
 * 2026-12-15).
 *
 * A build without an arm's feature holds none of the arm's codec, so it cannot
 * read the arm's body. Where the document says the build crosses the arm
 * (`unbuilt="cross"`), the decode reads past the body by what makes its
 * length: the numbers a gate, a length, a count, a tag or the end of a chain
 * reads, kept, and every other value skipped by its width. The body is handed
 * over as its bytes, and the frames after it are read as usual.
 *
 * What to read is data: a program of 64-bit words, which `sce-build`'s
 * `forge::cross_plan` prints from the same codec model the full read is
 * printed from, one routine per codec the crossing reaches. This header is its
 * one interpreter, the word-for-word port of the Rust runtime's
 * `sce_forge_runtime::cross`, whose documentation states the program's
 * format: a generated codec holds its program as a constant and calls
 * sce_forge_cross, and no code of the codecs it crosses.
 *
 * It judges nothing but what keeps it from the end of the body: a frame
 * shorter than what it says (SCE_FORGE_CODEC_NEED_MORE_BYTES), a ZInt past
 * its width (SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW), a length no integer of the
 * target holds (SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE), a tag no arm of a
 * variant inside the body names (SCE_FORGE_CODEC_UNDECLARED_ENUM_VALUE), and a
 * list or a chain whose entry takes no byte where the frame decides its end
 * (SCE_FORGE_CODEC_TOO_MANY_ELEMENTS). For every frame a build that reads the
 * arm accepts, the crossing consumes the same bytes.
 */

#ifndef SCE_C_FORGE_CROSS_H
#define SCE_C_FORGE_CROSS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/c/forge/codec.h"

#ifdef __cplusplus
extern "C" {
#endif

/* The slots a routine reads into, its inputs first. */
#define SCE_FORGE_CROSS_SLOTS 16u

/* The slot of an instruction that keeps nothing. */
#define SCE_FORGE_CROSS_NONE 0xFFu

enum {
    SCE_FORGE_CROSS_END = 0,
    SCE_FORGE_CROSS_TAKE = 1,
    SCE_FORGE_CROSS_PICK = 2,
    SCE_FORGE_CROSS_WORD = 3,
    SCE_FORGE_CROSS_ZINT = 4,
    SCE_FORGE_CROSS_QUIC = 5,
    SCE_FORGE_CROSS_SKIP = 6,
    SCE_FORGE_CROSS_REST = 7,
    SCE_FORGE_CROSS_CALL = 8,
    SCE_FORGE_CROSS_LIST = 9,
    SCE_FORGE_CROSS_CHAIN = 10,
    SCE_FORGE_CROSS_VARIANT = 11
};

enum {
    /* An input bound to bits of a slot. */
    SCE_FORGE_CROSS_INPUT_BITS = 0,
    /* An input of a constant. */
    SCE_FORGE_CROSS_INPUT_CONSTANT = 1,
    /* An input that says whether the entry before in a chain had an identifier. */
    SCE_FORGE_CROSS_INPUT_FOLLOWS = 2
};

/* The program a crossing reads by, and the frame it reads: the cursor and the
 * first refusal recorded, after which the rest of the frame is empty, as the
 * Rust reader's is. */
typedef struct {
    const uint64_t *words;
    size_t count;
    sce_forge_cursor_t c;
    sce_forge_codec_status_t status;
} sce_forge_cross_reader_t;

/* A word of the program as an index or a count: SIZE_MAX where no size_t
 * holds it, which names no word of any program. */
static inline size_t sce_forge_cross_index(uint64_t w) {
#if SIZE_MAX < UINT64_MAX
    if (w > (uint64_t)SIZE_MAX) {
        return SIZE_MAX;
    }
#endif
    return (size_t)w;
}

/* The word at `i`, and 0, which ends a routine, past the program's end. */
static inline uint64_t sce_forge_cross_word(const sce_forge_cross_reader_t *r, size_t i) {
    return i < r->count ? r->words[i] : 0u;
}

/* Byte `n` of `w`, counted from the least significant. */
static inline size_t sce_forge_cross_byte(uint64_t w, unsigned n) {
    return (size_t)((w >> (8u * n)) & 0xFFu);
}

/* `v` shifted right by `shift`, and 0 where the shift is the width or more. */
static inline uint64_t sce_forge_cross_shr(uint64_t v, size_t shift) {
    return shift < 64u ? v >> shift : 0u;
}

/* Slot `slot`, and 0 for a slot past the routine's. */
static inline uint64_t sce_forge_cross_slot(const uint64_t *slots, size_t slot) {
    return slot < SCE_FORGE_CROSS_SLOTS ? slots[slot] : 0u;
}

/* The bits of a slot a word names (its low byte the slot, its next the shift)
 * under `mask`. */
static inline uint64_t sce_forge_cross_bits(const uint64_t *slots, uint64_t w, uint64_t mask) {
    return sce_forge_cross_shr(sce_forge_cross_slot(slots, sce_forge_cross_byte(w, 0)), sce_forge_cross_byte(w, 1)) &
           mask;
}

/* Keep `value` in slot `at`, where the instruction keeps it. */
static inline void sce_forge_cross_keep(uint64_t *slots, size_t at, uint64_t value) {
    if (at < SCE_FORGE_CROSS_SLOTS) {
        slots[at] = value;
    }
}

/* Record `refusal` where nothing was recorded before, and end the frame. */
static inline void sce_forge_cross_fail(sce_forge_cross_reader_t *r, sce_forge_codec_status_t refusal) {
    if (r->status == SCE_FORGE_CODEC_OK) {
        r->status = refusal;
    }
    r->c.pos = r->c.len;
}

static inline bool sce_forge_cross_failed(const sce_forge_cross_reader_t *r) {
    return r->status != SCE_FORGE_CODEC_OK;
}

/* Consume `n` bytes; NEED_MORE_BYTES recorded where fewer remain. */
static inline void sce_forge_cross_advance(sce_forge_cross_reader_t *r, size_t n) {
    if (!sce_forge_cursor_advance(&r->c, n)) {
        sce_forge_cross_fail(r, SCE_FORGE_CODEC_NEED_MORE_BYTES);
    }
}

/* Whether the gate of `clauses` clauses from `i` holds. */
static inline bool sce_forge_cross_holds(const sce_forge_cross_reader_t *r, size_t i, size_t clauses,
                                         const uint64_t *slots) {
    if (clauses == 0u) {
        return true;
    }
    for (size_t c = 0u; c < clauses; ++c) {
        const uint64_t w = sce_forge_cross_word(r, i + 2u * c);
        const bool set =
            (sce_forge_cross_slot(slots, sce_forge_cross_byte(w, 0)) & sce_forge_cross_word(r, i + 2u * c + 1u)) != 0u;
        if (set == (sce_forge_cross_byte(w, 1) != 0u)) {
            return true;
        }
    }
    return false;
}

/* The integer of the `n` bytes at `bytes` in `order`: 0 big-endian, 1
 * little-endian. */
static inline uint64_t sce_forge_cross_integer(const uint8_t *bytes, size_t n, size_t order) {
    uint64_t acc = 0u;
    for (size_t k = 0u; k < n; ++k) {
        const uint8_t b = order == 1u ? bytes[n - 1u - k] : bytes[k];
        acc = (acc << 8) | (uint64_t)b;
    }
    return acc;
}

/* The `n` inputs from `i` as the callee's slots, `previous` the identifier of
 * the entry before in a chain where `has_previous`. Answers the index past the
 * inputs. */
static inline size_t sce_forge_cross_inputs(const sce_forge_cross_reader_t *r, size_t i, size_t n,
                                            const uint64_t *slots, bool has_previous, uint64_t previous,
                                            uint64_t *callee) {
    for (size_t k = 0u; k < SCE_FORGE_CROSS_SLOTS; ++k) {
        callee[k] = 0u;
    }
    for (size_t k = 0u; k < n && k < SCE_FORGE_CROSS_SLOTS; ++k) {
        const uint64_t w = sce_forge_cross_word(r, i + 2u * k);
        const uint64_t second = sce_forge_cross_word(r, i + 2u * k + 1u);
        switch (w & 0xFFu) {
        case SCE_FORGE_CROSS_INPUT_BITS:
            callee[k] = sce_forge_cross_bits(slots, w >> 8, second);
            break;
        case SCE_FORGE_CROSS_INPUT_CONSTANT:
            callee[k] = second;
            break;
        case SCE_FORGE_CROSS_INPUT_FOLLOWS:
            callee[k] = (has_previous && previous == second) ? 1u : 0u;
            break;
        default:
            callee[k] = 0u;
            break;
        }
    }
    return i + 2u * n;
}

static inline void sce_forge_cross_run(sce_forge_cross_reader_t *r, size_t pc, uint64_t *slots);

/* The entries of a list, `count` of them where `counted`, else as many as
 * the frame holds. Entries of one routine and the same inputs that take no
 * byte are alike: once one takes none, every one after it does, so a counted
 * list ends there whatever its count. */
static inline void sce_forge_cross_list(sce_forge_cross_reader_t *r, size_t routine, const uint64_t *inputs,
                                        bool counted, uint64_t count) {
    uint64_t entry[SCE_FORGE_CROSS_SLOTS];
    if (counted) {
        for (uint64_t n = 0u; n < count; ++n) {
            const size_t before = r->c.pos;
            for (size_t k = 0u; k < SCE_FORGE_CROSS_SLOTS; ++k) {
                entry[k] = inputs[k];
            }
            sce_forge_cross_run(r, routine, entry);
            if (sce_forge_cross_failed(r) || r->c.pos == before) {
                return;
            }
        }
        return;
    }
    while (sce_forge_cursor_remaining(&r->c) > 0u) {
        const size_t before = r->c.pos;
        for (size_t k = 0u; k < SCE_FORGE_CROSS_SLOTS; ++k) {
            entry[k] = inputs[k];
        }
        sce_forge_cross_run(r, routine, entry);
        if (r->c.pos == before && !sce_forge_cross_failed(r)) {
            sce_forge_cross_fail(r, SCE_FORGE_CODEC_TOO_MANY_ELEMENTS);
        }
    }
}

/* A chain's instruction, its operands read off the program. */
typedef struct {
    /* The routine of an entry. */
    size_t routine;
    /* Whether the chain ends at the entry whose end bits are clear, rather
     * than with its frame. */
    bool by_flag;
    /* The word naming the entry's end bits, and their mask. */
    uint64_t end_at;
    uint64_t end_mask;
    /* Whether an entry has an identifier, the word naming its bits and their
     * mask. */
    bool by_id;
    uint64_t id_at;
    uint64_t id_mask;
    /* Where the watches start, and how many there are. */
    size_t watches;
    size_t count;
    /* Where the inputs start, and how many an entry takes. */
    size_t inputs;
    size_t arity;
} sce_forge_cross_chain_t;

/* Read the chain's entries, setting each watch whose identifier an entry has. */
static inline void sce_forge_cross_chain(sce_forge_cross_reader_t *r, const sce_forge_cross_chain_t *chain,
                                         uint64_t *slots) {
    bool has_previous = false;
    uint64_t previous = 0u;
    uint64_t entry[SCE_FORGE_CROSS_SLOTS];
    for (;;) {
        if (!chain->by_flag && sce_forge_cursor_remaining(&r->c) == 0u) {
            return;
        }
        const size_t before = r->c.pos;
        (void)sce_forge_cross_inputs(r, chain->inputs, chain->arity, slots, has_previous, previous, entry);
        sce_forge_cross_run(r, chain->routine, entry);
        if (sce_forge_cross_failed(r)) {
            return;
        }
        if (r->c.pos == before) {
            sce_forge_cross_fail(r, SCE_FORGE_CODEC_TOO_MANY_ELEMENTS);
            return;
        }
        if (chain->by_id) {
            const uint64_t id = sce_forge_cross_bits(entry, chain->id_at, chain->id_mask);
            for (size_t k = 0u; k < chain->count; ++k) {
                if (sce_forge_cross_word(r, chain->watches + 2u * k) == id) {
                    const size_t watch = sce_forge_cross_index(sce_forge_cross_word(r, chain->watches + 2u * k + 1u));
                    sce_forge_cross_keep(slots, watch, 1u);
                }
            }
            has_previous = true;
            previous = id;
        }
        if (chain->by_flag && sce_forge_cross_bits(entry, chain->end_at, chain->end_mask) == 0u) {
            return;
        }
    }
}

/* Run the routine at `pc` over `slots`. */
static inline void sce_forge_cross_run(sce_forge_cross_reader_t *r, size_t pc, uint64_t *slots) {
    const size_t start = r->c.pos;
    uint64_t callee[SCE_FORGE_CROSS_SLOTS];
    while (!sce_forge_cross_failed(r)) {
        const uint64_t w = sce_forge_cross_word(r, pc);
        const uint64_t op = w & 0xFFu;
        if (op == SCE_FORGE_CROSS_END) {
            return;
        }
        const size_t clauses = sce_forge_cross_byte(w, 1);
        const bool on = sce_forge_cross_holds(r, pc + 1u, clauses, slots);
        pc += 1u + 2u * clauses;
        switch (op) {
        case SCE_FORGE_CROSS_TAKE: {
            if (on) {
                const uint64_t n = sce_forge_cross_word(r, pc);
                const size_t bytes = sce_forge_cross_index(n);
                if (bytes == SIZE_MAX && n != (uint64_t)SIZE_MAX) {
                    sce_forge_cross_fail(r, SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE);
                } else {
                    sce_forge_cross_advance(r, bytes);
                }
            }
            pc += 1u;
            break;
        }
        case SCE_FORGE_CROSS_PICK: {
            if (on) {
                /* The bytes of the routine read so far; none once the frame
                 * has failed. */
                const size_t head = r->c.pos - start;
                const size_t at = sce_forge_cross_index(sce_forge_cross_word(r, pc));
                const size_t n = sce_forge_cross_byte(w, 4);
                uint64_t value = 0u;
                if (at <= head && n <= head - at) {
                    value = sce_forge_cross_integer(r->c.data + start + at, n, sce_forge_cross_byte(w, 3));
                }
                const uint64_t shifted = sce_forge_cross_shr(value, sce_forge_cross_byte(w, 5));
                sce_forge_cross_keep(slots, sce_forge_cross_byte(w, 2), shifted & sce_forge_cross_word(r, pc + 1u));
            }
            pc += 2u;
            break;
        }
        case SCE_FORGE_CROSS_WORD: {
            if (on) {
                const size_t n = sce_forge_cross_byte(w, 4);
                const uint8_t *b = sce_forge_cursor_peek(&r->c, n);
                uint64_t value = 0u;
                if (b == NULL) {
                    sce_forge_cross_fail(r, SCE_FORGE_CODEC_NEED_MORE_BYTES);
                } else {
                    value = sce_forge_cross_integer(b, n, sce_forge_cross_byte(w, 3));
                    (void)sce_forge_cursor_advance(&r->c, n);
                }
                if (sce_forge_cross_byte(w, 2) != SCE_FORGE_CROSS_NONE) {
                    sce_forge_cross_keep(slots, sce_forge_cross_byte(w, 2), value);
                }
            }
            break;
        }
        case SCE_FORGE_CROSS_ZINT:
        case SCE_FORGE_CROSS_QUIC: {
            if (on) {
                uint64_t value = 0u;
                const sce_forge_codec_status_t st = op == SCE_FORGE_CROSS_ZINT
                                                        ? sce_forge_cursor_read_vle_u64(&r->c, &value)
                                                        : sce_forge_cursor_read_quic_varint_u64(&r->c, &value);
                if (st != SCE_FORGE_CODEC_OK) {
                    value = 0u;
                    sce_forge_cross_fail(r, st);
                }
                if (sce_forge_cross_byte(w, 2) != SCE_FORGE_CROSS_NONE) {
                    sce_forge_cross_keep(slots, sce_forge_cross_byte(w, 2), value);
                }
            }
            break;
        }
        case SCE_FORGE_CROSS_SKIP: {
            if (on) {
                const uint64_t length = sce_forge_cross_bits(slots, w >> 16, sce_forge_cross_word(r, pc));
                const uint64_t addend = sce_forge_cross_word(r, pc + 1u);
                /* The addend is signed, in two's complement. */
                bool in_range;
                uint64_t n;
                if ((addend >> 63) == 0u) {
                    in_range = length <= UINT64_MAX - addend;
                    n = length + addend;
                } else {
                    const uint64_t less = ~addend + 1u;
                    in_range = length >= less;
                    n = length - less;
                }
                const size_t bytes = sce_forge_cross_index(n);
                if (!in_range || (bytes == SIZE_MAX && n != (uint64_t)SIZE_MAX)) {
                    sce_forge_cross_fail(r, SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE);
                } else {
                    sce_forge_cross_advance(r, bytes);
                }
            }
            pc += 2u;
            break;
        }
        case SCE_FORGE_CROSS_REST: {
            if (on) {
                r->c.pos = r->c.len;
            }
            break;
        }
        case SCE_FORGE_CROSS_CALL: {
            const size_t routine = sce_forge_cross_index(sce_forge_cross_word(r, pc));
            const size_t next =
                sce_forge_cross_inputs(r, pc + 1u, sce_forge_cross_byte(w, 2), slots, false, 0u, callee);
            if (on) {
                sce_forge_cross_run(r, routine, callee);
            }
            pc = next;
            break;
        }
        case SCE_FORGE_CROSS_LIST: {
            const size_t routine = sce_forge_cross_index(sce_forge_cross_word(r, pc));
            const uint64_t count = sce_forge_cross_bits(slots, w >> 32, sce_forge_cross_word(r, pc + 1u));
            const bool counted = sce_forge_cross_byte(w, 3) != 0u;
            const size_t next =
                sce_forge_cross_inputs(r, pc + 2u, sce_forge_cross_byte(w, 2), slots, false, 0u, callee);
            if (on) {
                sce_forge_cross_list(r, routine, callee, counted, count);
            }
            pc = next;
            break;
        }
        case SCE_FORGE_CROSS_CHAIN: {
            sce_forge_cross_chain_t chain;
            chain.routine = sce_forge_cross_index(sce_forge_cross_word(r, pc));
            chain.by_flag = sce_forge_cross_byte(w, 3) != 0u;
            chain.end_at = sce_forge_cross_word(r, pc + 1u);
            chain.end_mask = sce_forge_cross_word(r, pc + 2u);
            chain.by_id = sce_forge_cross_byte(w, 5) != 0u;
            chain.id_at = chain.by_id ? sce_forge_cross_word(r, pc + 3u) : 0u;
            chain.id_mask = chain.by_id ? sce_forge_cross_word(r, pc + 4u) : 0u;
            chain.watches = pc + 5u;
            chain.count = sce_forge_cross_byte(w, 4);
            chain.inputs = pc + 5u + 2u * chain.count;
            chain.arity = sce_forge_cross_byte(w, 2);
            if (on) {
                sce_forge_cross_chain(r, &chain, slots);
            }
            pc = chain.inputs + 2u * chain.arity;
            break;
        }
        case SCE_FORGE_CROSS_VARIANT: {
            uint64_t tag;
            if (sce_forge_cross_byte(w, 2) != 0u) {
                const uint8_t *peeked = sce_forge_cursor_peek(&r->c, 1u);
                uint64_t head = 0u;
                if (peeked == NULL) {
                    sce_forge_cross_fail(r, SCE_FORGE_CODEC_NEED_MORE_BYTES);
                } else {
                    head = (uint64_t)*peeked;
                }
                tag = sce_forge_cross_shr(head, sce_forge_cross_byte(sce_forge_cross_word(r, pc), 1)) &
                      sce_forge_cross_word(r, pc + 1u);
            } else {
                tag = sce_forge_cross_bits(slots, sce_forge_cross_word(r, pc), sce_forge_cross_word(r, pc + 1u));
            }
            pc += 2u;
            bool taken = false;
            const size_t arms = sce_forge_cross_byte(w, 3);
            for (size_t k = 0u; k < arms; ++k) {
                const uint64_t value = sce_forge_cross_word(r, pc);
                const size_t routine = sce_forge_cross_index(sce_forge_cross_word(r, pc + 1u));
                const uint64_t arity_word = sce_forge_cross_word(r, pc + 2u);
                const size_t arity = arity_word > (uint64_t)SCE_FORGE_CROSS_SLOTS ? 0u : (size_t)arity_word;
                const size_t next = sce_forge_cross_inputs(r, pc + 3u, arity, slots, false, 0u, callee);
                if (!taken && value == tag) {
                    sce_forge_cross_run(r, routine, callee);
                    taken = true;
                }
                pc = next;
            }
            if (sce_forge_cross_byte(w, 4) != 0u) {
                const size_t routine = sce_forge_cross_index(sce_forge_cross_word(r, pc));
                const uint64_t arity_word = sce_forge_cross_word(r, pc + 1u);
                const size_t arity = arity_word > (uint64_t)SCE_FORGE_CROSS_SLOTS ? 0u : (size_t)arity_word;
                const size_t next = sce_forge_cross_inputs(r, pc + 2u, arity, slots, false, 0u, callee);
                if (!taken) {
                    sce_forge_cross_run(r, routine, callee);
                    taken = true;
                }
                pc = next;
            }
            if (!taken) {
                sce_forge_cross_fail(r, SCE_FORGE_CODEC_UNDECLARED_ENUM_VALUE);
            }
            break;
        }
        default:
            sce_forge_cross_fail(r, SCE_FORGE_CODEC_UNDECLARED_ENUM_VALUE);
            return;
        }
    }
}

/* Read past the body the routine at `at` of `program` (`count` words)
 * crosses, from `cursor`: SCE_FORGE_CODEC_OK with `*body` and `*len` the
 * bytes it read past, lent from the frame, and `cursor` past them; or the
 * refusal that kept it from the body's end, `cursor` where it was. */
static inline sce_forge_codec_status_t sce_forge_cross(sce_forge_cursor_t *cursor, const uint64_t *program,
                                                       size_t count, size_t at, const uint8_t **body, size_t *len) {
    sce_forge_cross_reader_t r;
    uint64_t slots[SCE_FORGE_CROSS_SLOTS];
    r.words = program;
    r.count = count;
    r.c = *cursor;
    r.status = SCE_FORGE_CODEC_OK;
    for (size_t k = 0u; k < SCE_FORGE_CROSS_SLOTS; ++k) {
        slots[k] = 0u;
    }
    sce_forge_cross_run(&r, at, slots);
    if (r.status != SCE_FORGE_CODEC_OK) {
        return r.status;
    }
    *body = cursor->data + cursor->pos;
    *len = r.c.pos - cursor->pos;
    cursor->pos = r.c.pos;
    return SCE_FORGE_CODEC_OK;
}

/* sce_forge_cross, the body copied into `out`, an array of `cap` bytes, and
 * its length into `*len`: what a value that holds a crossed arm holds. A body
 * past `cap` is refused with SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE, `cursor`
 * where it was and `out` as it was, as is any refusal of the crossing. */
static inline sce_forge_codec_status_t sce_forge_cross_into(sce_forge_cursor_t *cursor, const uint64_t *program,
                                                            size_t count, size_t at, uint8_t *out, size_t cap,
                                                            size_t *len) {
    sce_forge_cursor_t c = *cursor;
    const uint8_t *body = NULL;
    size_t n = 0u;
    const sce_forge_codec_status_t st = sce_forge_cross(&c, program, count, at, &body, &n);
    if (st != SCE_FORGE_CODEC_OK) {
        return st;
    }
    if (n > cap) {
        return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;
    }
    for (size_t k = 0u; k < n; ++k) {
        out[k] = body[k];
    }
    *len = n;
    *cursor = c;
    return SCE_FORGE_CODEC_OK;
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_C_FORGE_CROSS_H */
