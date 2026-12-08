// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the checked caller of a seam is written with (docs/adr/0170, the
// amendment of order step 6, items 5 and 7, and the amendment for a C11 machine
// that calls a seam): the fault a call answers when it breaks its contract, the
// clock a call is timed by, and the reading of a contract's clause at a call.
//
// The header of a seam (`sce-codegen`, `sce:kind="seam"`) includes this one and
// defines, for each operation, a function that checks the clauses reading only
// the operation's parameters and its result, calls the body, and measures the
// time it took. A generated machine calls a seam through those functions alone:
// a C11 machine as they are, and a C++ machine through the entry the header
// declares over each (the amendment for a C++ machine that calls a seam), a
// function of external linkage that takes and answers each value in a type C
// and C++ spell alike.
//
// A clause is read as the contract module reads it: an integer in 128 bits, wide
// enough for every bounded integer a seam declares, a byte string and a text as
// their bytes. C defines no result for an overflow, a division by zero or a
// reading outside an array, so every such operation here answers through a
// flag instead: a clause holds when its condition is true and every operation
// it evaluated was defined, and a clause that does not hold is a breach of the
// contract. The Rust caller panics where this one answers a breach.
//
// The reading needs a 128-bit integer, which a compiler says it has by
// `__SIZEOF_INT128__`. Where it has none, SCE_SEAM_CHECKED_CALLS is not
// defined, the header of a seam declares its world, its operations and its
// abstraction and no checked caller, and a machine that calls a seam does not
// compile, saying so. A body of a seam and its world compile on every target.
//
// No heap, no global, no library call: the header includes the three headers a
// freestanding implementation has.

#ifndef SCE_SEAM_CALL_H
#define SCE_SEAM_CALL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// The event a machine receives when a call it made of a seam broke a clause the
// call checks, as the Rust runtime's SEAM_CONTRACT_EVENT names it.
#define SCE_SEAM_CONTRACT_EVENT "error.seam.contract"

// The event a machine receives when a call it made of a seam returned later
// than the operation's `<sce:returns within>`, as the Rust runtime's
// SEAM_TIMEOUT_EVENT names it.
#define SCE_SEAM_TIMEOUT_EVENT "error.seam.timeout"

// The deployment's clock a call is timed by: microseconds since an origin of
// its own choosing, never decreasing. The type of `sce_clock_read_us_fn`
// (`sce/clock.h`), so one function serves a machine's clock and a seam's.
typedef uint64_t (*sce_seam_clock_fn)(void *user_data);

// How a call broke its contract.
typedef enum {
    // The call kept its contract.
    SCE_SEAM_FAULT_NONE = 0,
    // A clause that reads only the operation's parameters and its result did
    // not hold of the call.
    SCE_SEAM_FAULT_CONTRACT = 1,
    // The operation returned later than its `<sce:returns within>` allows.
    SCE_SEAM_FAULT_TIMEOUT = 2
} sce_seam_fault_kind_t;

// A breach of a seam's contract at a call, value for value with the Rust
// runtime's `SeamBreach`. Every text is a string literal of the seam's header,
// so a fault is copied freely and outlives the call.
typedef struct sce_seam_fault {
    sce_seam_fault_kind_t kind;
    // The name of the seam's document.
    const char *seam;
    // The operation called.
    const char *operation;
    // For SCE_SEAM_FAULT_CONTRACT, the clause that did not hold, as the
    // document writes it after `requires` or `ensures`; NULL otherwise.
    const char *clause;
    // For SCE_SEAM_FAULT_TIMEOUT, the microseconds the operation's
    // `<sce:returns within>` allows, and the microseconds the call took by the
    // deployment's clock; zero otherwise.
    uint64_t within_us;
    uint64_t took_us;
} sce_seam_fault_t;

// Record in `fault` that `clause` of `operation` of `seam` did not hold. Answers
// false, what a checked call that broke its contract answers.
static inline bool sce_seam_contract_fault(sce_seam_fault_t *fault, const char *seam, const char *operation,
                                           const char *clause) {
    fault->kind = SCE_SEAM_FAULT_CONTRACT;
    fault->seam = seam;
    fault->operation = operation;
    fault->clause = clause;
    fault->within_us = 0u;
    fault->took_us = 0u;
    return false;
}

// Record in `fault` that `operation` of `seam` took `took_us` microseconds, more
// than the `within_us` it is allowed. Answers false, as
// sce_seam_contract_fault does.
static inline bool sce_seam_timeout_fault(sce_seam_fault_t *fault, const char *seam, const char *operation,
                                          uint64_t within_us, uint64_t took_us) {
    fault->kind = SCE_SEAM_FAULT_TIMEOUT;
    fault->seam = seam;
    fault->operation = operation;
    fault->clause = NULL;
    fault->within_us = within_us;
    fault->took_us = took_us;
    return false;
}

// The microseconds from `started` to `now`, two readings of one clock: zero
// where the clock went back, as the Rust caller's saturating difference is.
static inline uint64_t sce_seam_elapsed(uint64_t started, uint64_t now) {
    return now > started ? now - started : 0u;
}

// Clear the `size` bytes at `at`: what an entry starts the place of an
// operation's answer at, so that no byte of it is read before it is written.
static inline void sce_seam_clear(void *at, size_t size) {
    unsigned char *bytes = (unsigned char *)at;
    for (size_t i = 0u; i < size; ++i) {
        bytes[i] = 0u;
    }
}

// Hand a byte string out of an entry: copy into `out`, a buffer of `cap` bytes,
// the bytes a buffer of `bound` bytes at `data` holds `len` of, as far as both
// buffers reach, and answer `len`. The length is the body's own, never cut to
// what was copied: a caller that reads one past `cap` was answered a byte
// string its type does not hold, and refuses it whole.
static inline size_t sce_seam_copy_bytes(uint8_t *out, size_t cap, const uint8_t *data, size_t len, size_t bound) {
    for (size_t i = 0u; i < len && i < bound && i < cap; ++i) {
        out[i] = data[i];
    }
    return len;
}

// Hand a text out of an entry: copy into `out`, a buffer of `cap` bytes, the
// characters a buffer of `bound` bytes and a terminator's at `data` holds
// before its first NUL, as far as `cap` holds them with a NUL after them, which
// is written wherever `cap` holds a byte. No byte past `bound` is read.
static inline void sce_seam_copy_text(char *out, size_t cap, const char *data, size_t bound) {
    size_t len = 0u;
    if (cap == 0u) {
        return;
    }
    while (len < bound && len + 1u < cap && data[len] != '\0') {
        out[len] = data[len];
        ++len;
    }
    out[len] = '\0';
}

#if defined(__SIZEOF_INT128__)

// Defined where this compiler reads a contract at a call: the header of a seam
// defines its checked caller under it, and a machine that calls a seam requires
// it.
#define SCE_SEAM_CHECKED_CALLS 1

// The integer a clause is read in. `__extension__` because ISO C names no
// 128-bit type, and the compilers that have one say so under `-pedantic`.
__extension__ typedef __int128 sce_seam_int_t;
__extension__ typedef unsigned __int128 sce_seam_uint_t;

// The greatest and the least value of sce_seam_int_t.
#define SCE_SEAM_INT_MAX ((sce_seam_int_t)(~(sce_seam_uint_t)0 >> 1))
#define SCE_SEAM_INT_MIN (-SCE_SEAM_INT_MAX - 1)

// An operation of a clause that has no value: clear `defined`, and answer zero,
// which nothing reads as the clause's value.
static inline sce_seam_int_t sce_seam_undefined(bool *defined) {
    *defined = false;
    return 0;
}

// `a + b`, or no value where the sum leaves the 128 bits.
static inline sce_seam_int_t sce_seam_add(sce_seam_int_t a, sce_seam_int_t b, bool *defined) {
    if ((b > 0 && a > SCE_SEAM_INT_MAX - b) || (b < 0 && a < SCE_SEAM_INT_MIN - b)) {
        return sce_seam_undefined(defined);
    }
    return a + b;
}

// `a - b`, or no value where the difference leaves the 128 bits.
static inline sce_seam_int_t sce_seam_sub(sce_seam_int_t a, sce_seam_int_t b, bool *defined) {
    if ((b < 0 && a > SCE_SEAM_INT_MAX + b) || (b > 0 && a < SCE_SEAM_INT_MIN + b)) {
        return sce_seam_undefined(defined);
    }
    return a - b;
}

// `-a`, or no value for the least integer, which has no negation.
static inline sce_seam_int_t sce_seam_neg(sce_seam_int_t a, bool *defined) {
    if (a == SCE_SEAM_INT_MIN) {
        return sce_seam_undefined(defined);
    }
    return -a;
}

// `a * b`, or no value where the product leaves the 128 bits. Two factors of at
// most 63 bits and a sign, which every signed integer a seam declares and every
// unsigned one below 2^63 is, have a product within them, and are multiplied
// with no division.
static inline sce_seam_int_t sce_seam_mul(sce_seam_int_t a, sce_seam_int_t b, bool *defined) {
    const sce_seam_int_t half = (sce_seam_int_t)1 << 63;
    if (a >= -half && a <= half && b >= -half && b <= half) {
        return a * b;
    }
    if (a > 0) {
        if (b > 0) {
            if (a > SCE_SEAM_INT_MAX / b) {
                return sce_seam_undefined(defined);
            }
        } else if (b < SCE_SEAM_INT_MIN / a) {
            return sce_seam_undefined(defined);
        }
    } else if (b > 0) {
        if (a < SCE_SEAM_INT_MIN / b) {
            return sce_seam_undefined(defined);
        }
    } else if (a != 0 && b < SCE_SEAM_INT_MAX / a) {
        return sce_seam_undefined(defined);
    }
    return a * b;
}

// The quotient of `a` by `b`, truncated toward zero as the expression
// language's is, or no value for a division by zero and for the one quotient
// that leaves the 128 bits.
static inline sce_seam_int_t sce_seam_div(sce_seam_int_t a, sce_seam_int_t b, bool *defined) {
    if (b == 0 || (a == SCE_SEAM_INT_MIN && b == -1)) {
        return sce_seam_undefined(defined);
    }
    return a / b;
}

// The remainder of that quotient, of the sign of `a`, or no value where the
// quotient has none.
static inline sce_seam_int_t sce_seam_rem(sce_seam_int_t a, sce_seam_int_t b, bool *defined) {
    if (b == 0 || (a == SCE_SEAM_INT_MIN && b == -1)) {
        return sce_seam_undefined(defined);
    }
    return a % b;
}

// A byte string as a clause reads it: its bytes and their count.
typedef struct sce_seam_view {
    const uint8_t *data;
    size_t len;
} sce_seam_view_t;

// The `len` bytes at `data`.
static inline sce_seam_view_t sce_seam_view(const uint8_t *data, size_t len) {
    sce_seam_view_t view;
    view.data = data;
    view.len = len;
    return view;
}

// The byte string a buffer of `bound` bytes holds `len` of. A length past the
// bound is no byte string of the type, which a proved body never answers; it is
// read as the whole buffer, so no byte outside it is read.
static inline sce_seam_view_t sce_seam_bytes(const uint8_t *data, size_t len, size_t bound) {
    return sce_seam_view(data, len <= bound ? len : bound);
}

// A text as a clause reads it, a byte string of its bytes: those of a buffer of
// `bound` bytes and a terminator's before its first NUL, and no byte past
// `bound` is read.
static inline sce_seam_view_t sce_seam_text(const char *data, size_t bound) {
    size_t len = 0u;
    while (len < bound && data[len] != '\0') {
        ++len;
    }
    return sce_seam_view((const uint8_t *)data, len);
}

// The bytes of an array of truth values, integers or values of an enumeration,
// `size` bytes at `items`: two such arrays of one type are equal where their
// bytes are, since none of the three has a byte of padding.
static inline sce_seam_view_t sce_seam_items(const void *items, size_t size) {
    return sce_seam_view((const uint8_t *)items, size);
}

// Whether two byte strings hold the same bytes.
static inline bool sce_seam_same_bytes(sce_seam_view_t a, sce_seam_view_t b) {
    if (a.len != b.len) {
        return false;
    }
    for (size_t i = 0u; i < a.len; ++i) {
        if (a.data[i] != b.data[i]) {
            return false;
        }
    }
    return true;
}

// The bytes of `bytes` from `from` up to `to`, or no value, read as the empty
// byte string, where they do not lie within it.
static inline sce_seam_view_t sce_seam_slice(sce_seam_view_t bytes, sce_seam_int_t from, sce_seam_int_t to,
                                             bool *defined) {
    if (from < 0 || from > to || to > (sce_seam_int_t)bytes.len) {
        *defined = false;
        return sce_seam_view(bytes.data, 0u);
    }
    return sce_seam_view(bytes.data + (size_t)from, (size_t)(to - from));
}

// The place `index` names in an array of `count` elements, or no value, read
// as the first place, where it names none.
static inline size_t sce_seam_index(sce_seam_int_t index, size_t count, bool *defined) {
    if (index < 0 || index >= (sce_seam_int_t)count) {
        *defined = false;
        return 0u;
    }
    return (size_t)index;
}

#endif  // __SIZEOF_INT128__

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SCE_SEAM_CALL_H
