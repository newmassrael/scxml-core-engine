// SCE-MAP: every_form:13 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_EVERY_FORM_H
#define SCE_C_GENERATED_EVERY_FORM_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include "sce/c/forge/bytes.h"
#include "sce/seam_call.h"
#include "tx_result.h"
#include "init_outcome.h"

#ifdef __cplusplus
extern "C" {
#endif

#ifndef SCE_STATIC_BYTES_16
#define SCE_STATIC_BYTES_16
/* SCE Accepted Subset §2.15: a `bytes` of at most 16 bytes. */
typedef struct {
    uint8_t data[16];
    size_t len;
} sce_static_bytes_16_t;

static inline sce_static_bytes_16_t sce_static_bytes_16_of(sce_forge_bytes_view_t bytes) {
    sce_static_bytes_16_t value = { { 0 }, 0 };
    for (size_t i = 0; i < bytes.len && i < 16u; ++i) {
        value.data[i] = bytes.data[i];
    }
    value.len = bytes.len < 16u ? bytes.len : 16u;
    return value;
}
#endif

/* A `list<uint8>[3..3]`: its 3 elements held in a struct, so it is passed and returned as one value. */
typedef struct {
    uint8_t items[3];
} every_form_uint8_array_3_t;

/* The world below the seam `every_form` (docs/adr/0170, D1 and D2): the calls an
 * implementation makes, each a precondition it keeps and a postcondition it may
 * assume. A deployment completes `struct every_form_world` and defines each call, an
 * adapter to its stack below the seam.
 *
 * The world state its contracts read:
 * - `sent`, `bytes[16]`, initially empty.
 * - `lent`, `uint8`, initially `0`.
 */
typedef struct every_form_world every_form_world_t;

/* The handle `frame_buffer`: a value the world gives and takes back, a pointer to the
 * struct only the world completes, NULL where an optional handle is none. An
 * implementation holds it and neither reads through it nor computes with it. */
typedef struct every_form_frame_buffer *every_form_frame_buffer_t;

/* The world call `borrow`.
 *
 * Ensures `lent >= old(lent)`.
 */
every_form_frame_buffer_t every_form_world_borrow(every_form_world_t *world);

/* The world call `release`.
 *
 * Requires `lent > 0`.
 *
 * Ensures `lent + 1 === old(lent)`.
 */
void every_form_world_release(every_form_world_t *world, every_form_frame_buffer_t buffer);

/* The implementation of the seam `every_form` (docs/adr/0170, D1 and D2), which a
 * deployment completes as `struct every_form`: its fields are handles, NULL for none,
 * fixed arrays of them and values of the abstract state's bounded types. */
typedef struct every_form every_form_t;

/* The initialisation: its success with the implementation's state made in `*self`, whose abstraction is `every_form_initial_state()`, or the declared failure the world refused it with, `*self` made of nothing.
 *
 * Requires `budget > 0`.
 *
 * Ensures `result === init_outcome.ready ? world.lent === 0 : true`.
 *
 * Fails with `refused`, a declared failure the caller handles.
 */
InitOutcome_t every_form_init(every_form_t *self, every_form_world_t *world, uint32_t budget);

/* The operation `tx`.
 *
 * Requires `open && len(frame) > 2`.
 *
 * Ensures `result === tx_result.sent ? slice(world.sent, 0, 2) === slice(frame, 0, 2) : world.sent === old(world.sent)`.
 * Ensures `last === result && count === old(count) + 1`.
 *
 * Fails with `dropped`, a declared failure the caller handles.
 *
 * Returns within 250 us.
 */
TxResult_t every_form_tx(every_form_t *self, every_form_world_t *world, const sce_static_bytes_16_t *frame);

/* The operation `close`.
 *
 * Ensures `!open`.
 */
void every_form_close(every_form_t *self, every_form_world_t *world);

/* The abstract state of the seam `every_form` (docs/adr/0170, D1), what its
 * contracts read of an implementation's state:
 * - `open`, `bool`, initially `false`.
 * - `count`, `int16`, initially `-3`.
 * - `last`, `enum:tx_result`, initially `dropped`.
 * - `marks`, `list<uint8>[3..3]`, initially `1, 2, 3`.
 */
typedef struct every_form_state {
    bool open;
    int16_t count;
    TxResult_t last;
    every_form_uint8_array_3_t marks;
} every_form_state_t;

/* The abstract state before the first operation, each field's `initial`. */
static inline every_form_state_t every_form_initial_state(void) {
    every_form_state_t state;
    memset(&state, 0, sizeof(state));
    state.open = false;
    state.count = -3;
    state.last = TX_RESULT_DROPPED;
    state.marks.items[0] = 1;
    state.marks.items[1] = 2;
    state.marks.items[2] = 3;
    return state;
}

/* `abs` (docs/adr/0170, D3): the abstract state the implementation's state stands
 * for. It reads only fields of the production build. */
every_form_state_t every_form_abstract(const every_form_t *self);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool every_form_invariant(const every_form_t *self);

#ifdef SCE_SEAM_CHECKED_CALLS

/* The checked caller of the seam `every_form` (docs/adr/0170, the amendment of
 * order step 6, items 5 and 7): a body over its world, each call timed by
 * `clock`, the deployment's clock in microseconds, which is handed `clock_data`.
 * A deployment fills one and hands it to the machine that calls the seam; it
 * borrows the body and the world, which outlive it. Before the body runs a call
 * checks each precondition that reads only the parameters, and after, each
 * postcondition that reads only the parameters and the result, and the time the
 * call took against the operation's `<sce:returns within>`. A clause that reads
 * the abstract state or the world is the body's proof's (D4). `clock` is read
 * by a call of an operation that returns within a time, and by no other.
 *
 * Compiled where the compiler reads a contract's integers in 128 bits
 * (`sce/seam_call.h`); a body and its world need none of it. */
typedef struct every_form_caller {
    every_form_t *body;
    every_form_world_t *world;
    sce_seam_clock_fn clock;
    void *clock_data;
} every_form_caller_t;

/* The operation `tx`, checked at the call.
 * True when the call kept its contract, with `*sce_seam_result` its result.
 * False, with `*sce_seam_fault` the breach and `*sce_seam_result` as it was,
 * when it returned later than it is due.
 */
static inline bool every_form_call_tx(every_form_caller_t *sce_seam_caller, const sce_static_bytes_16_t *frame, TxResult_t *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {
    const uint64_t sce_seam_started = sce_seam_caller->clock(sce_seam_caller->clock_data);
    const TxResult_t result = every_form_tx(sce_seam_caller->body, sce_seam_caller->world, frame);
    const uint64_t sce_seam_took =
        sce_seam_elapsed(sce_seam_started, sce_seam_caller->clock(sce_seam_caller->clock_data));
    if (sce_seam_took > UINT64_C(250)) {
        return sce_seam_timeout_fault(sce_seam_fault, "every_form", "tx", UINT64_C(250), sce_seam_took);
    }
    *sce_seam_result = result;
    return true;
}

/* The operation `close`, checked at the call.
 * True when the call kept its contract.
 * It declares no clause a call checks and no time to return within, so it is never false.
 */
static inline bool every_form_call_close(every_form_caller_t *sce_seam_caller, sce_seam_fault_t *sce_seam_fault) {
    (void)sce_seam_fault;
    every_form_close(sce_seam_caller->body, sce_seam_caller->world);
    return true;
}

/* The entries of the seam `every_form` (docs/adr/0170, the amendment for a C++
 * machine that calls a seam): each checked call above behind a function of
 * external linkage whose every parameter is a type C and C++ spell alike. A
 * machine compiled as C++ reads no header of the C runtimes: it declares these
 * prototypes itself and calls the seam through them. A value of an enumeration
 * crosses as the number its document declares for it, a byte string as its
 * bytes and their count, a text as its characters and a NUL, and a record
 * field by field.
 *
 * An entry answers how its call broke the operation's contract, a value of
 * sce_seam_fault_kind_t as an int: SCE_SEAM_FAULT_NONE with the operation's
 * answer in the places given for it; or the breach, with the clause that did
 * not hold in `*sce_seam_clause`, or the time allowed and the time taken in
 * `*sce_seam_within_us` and `*sce_seam_took_us`, and every place of the answer
 * as it was. A byte string is answered with the length the body gave, which a
 * caller holds to its buffer.
 *
 * Declared wherever the checked caller is, and defined by the one C source of
 * a program that defines EVERY_FORM_SEAM_ENTRIES before it includes this header: the
 * source that holds the seam's body, or one beside it. */
int every_form_enter_tx(struct every_form_caller *sce_seam_caller, const uint8_t *frame, size_t sce_seam_len_frame, uint64_t *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);
int every_form_enter_close(struct every_form_caller *sce_seam_caller, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);

#ifdef EVERY_FORM_SEAM_ENTRIES

/* The entry of the operation `tx`: its checked call, `every_form_call_tx`, behind types C and C++ spell alike.
 */
int every_form_enter_tx(struct every_form_caller *sce_seam_caller, const uint8_t *frame, size_t sce_seam_len_frame, uint64_t *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    const sce_forge_bytes_view_t sce_seam_view_frame = { frame, sce_seam_len_frame };
    const sce_static_bytes_16_t sce_seam_held_frame = sce_static_bytes_16_of(sce_seam_view_frame);
    TxResult_t sce_seam_answer;
    sce_seam_clear(&sce_seam_answer, sizeof(sce_seam_answer));
    if (!every_form_call_tx(sce_seam_caller, &sce_seam_held_frame, &sce_seam_answer, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    *sce_seam_out = (uint64_t)sce_seam_answer;
    return (int)SCE_SEAM_FAULT_NONE;
}

/* The entry of the operation `close`: its checked call, `every_form_call_close`, behind types C and C++ spell alike.
 */
int every_form_enter_close(struct every_form_caller *sce_seam_caller, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    if (!every_form_call_close(sce_seam_caller, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    return (int)SCE_SEAM_FAULT_NONE;
}

#endif  /* EVERY_FORM_SEAM_ENTRIES */

#else  /* SCE_SEAM_CHECKED_CALLS */
#ifdef EVERY_FORM_SEAM_ENTRIES
#error "EVERY_FORM_SEAM_ENTRIES asks for the entries of the seam every_form, and sce/seam_call.h checks a call only where the compiler has a 128-bit integer"
#endif
#endif  /* SCE_SEAM_CHECKED_CALLS */

#ifdef __cplusplus
}
#endif

#endif  /* SCE_C_GENERATED_EVERY_FORM_H */
