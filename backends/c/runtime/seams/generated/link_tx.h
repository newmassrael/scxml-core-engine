// SCE-GENERATED — DO NOT EDIT
// source-hash: 5b7baf262fbf6739ca6b597dd20dd0452b3dc6433a557b7334b3d49056c34b03
// source: link_tx.scxml
// SCE-MAP: link_tx.scxml:22 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_LINK_TX_H
#define SCE_C_GENERATED_LINK_TX_H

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

#ifndef SCE_STATIC_BYTES_64
#define SCE_STATIC_BYTES_64
/* SCE Accepted Subset §2.15: a `bytes` of at most 64 bytes. */
typedef struct {
    uint8_t data[64];
    size_t len;
} sce_static_bytes_64_t;

static inline sce_static_bytes_64_t sce_static_bytes_64_of(sce_forge_bytes_view_t bytes) {
    sce_static_bytes_64_t value = { { 0 }, 0 };
    for (size_t i = 0; i < bytes.len && i < 64u; ++i) {
        value.data[i] = bytes.data[i];
    }
    value.len = bytes.len < 64u ? bytes.len : 64u;
    return value;
}
#endif

/* A `bytes[frame_max=64]`, named by the limit `frame_max`, not by its number, so code
 * that names it compiles unchanged at every number a deployment gives the limit. */
typedef sce_static_bytes_64_t link_tx_bytes_frame_max_t;

static inline link_tx_bytes_frame_max_t link_tx_bytes_frame_max_of(sce_forge_bytes_view_t bytes) {
    return sce_static_bytes_64_of(bytes);
}

/* The world below the seam `link_tx` (docs/adr/0170, D1 and D2): the calls an
 * implementation makes, each a precondition it keeps and a postcondition it may
 * assume. A deployment completes `struct link_tx_world` and defines each call, an
 * adapter to its stack below the seam.
 *
 * The world state its contracts read:
 * - `sent`, `bytes[frame_max=64]`, initially empty.
 * - `frames`, `uint64`, initially `0`.
 */
typedef struct link_tx_world link_tx_world_t;

/* The handle `frame_buffer`: a value the world gives and takes back, a pointer to the
 * struct only the world completes, NULL where an optional handle is none. An
 * implementation holds it and neither reads through it nor computes with it. */
typedef struct link_tx_frame_buffer *link_tx_frame_buffer_t;

/* The world call `transmit`.
 *
 * Ensures `result === tx_result.sent ? sent === bytes : sent === old(sent)`.
 * Ensures `result === tx_result.sent ? frames === old(frames) + 1 : frames === old(frames)`.
 */
TxResult_t link_tx_world_transmit(link_tx_world_t *world, const link_tx_bytes_frame_max_t *bytes);

/* The implementation of the seam `link_tx` (docs/adr/0170, D1 and D2), which a
 * deployment completes as `struct link_tx`: its fields are handles, NULL for none,
 * fixed arrays of them and values of the abstract state's bounded types. */
typedef struct link_tx link_tx_t;

/* The initialisation: its success with the implementation's state made in `*self`, whose abstraction is `link_tx_initial_state()`, or the declared failure the world refused it with, `*self` made of nothing.
 *
 * Fails with `refused`, a declared failure the caller handles.
 */
InitOutcome_t link_tx_init(link_tx_t *self, link_tx_world_t *world);

/* The operation `tx`.
 *
 * Requires `open`.
 *
 * Ensures `result === tx_result.sent ? world.sent === frame : world.sent === old(world.sent)`.
 * Ensures `result === tx_result.sent ? world.frames === old(world.frames) + 1 : world.frames === old(world.frames)`.
 */
TxResult_t link_tx_tx(link_tx_t *self, link_tx_world_t *world, const link_tx_bytes_frame_max_t *frame);

/* The abstract state of the seam `link_tx` (docs/adr/0170, D1), what its
 * contracts read of an implementation's state:
 * - `open`, `bool`, initially `true`.
 */
typedef struct link_tx_state {
    bool open;
} link_tx_state_t;

/* The abstract state before the first operation, each field's `initial`. */
static inline link_tx_state_t link_tx_initial_state(void) {
    link_tx_state_t state;
    memset(&state, 0, sizeof(state));
    state.open = true;
    return state;
}

/* `abs` (docs/adr/0170, D3): the abstract state the implementation's state stands
 * for. It reads only fields of the production build. */
link_tx_state_t link_tx_abstract(const link_tx_t *self);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool link_tx_invariant(const link_tx_t *self);

#ifdef SCE_SEAM_CHECKED_CALLS

/* The checked caller of the seam `link_tx` (docs/adr/0170, the amendment of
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
typedef struct link_tx_caller {
    link_tx_t *body;
    link_tx_world_t *world;
    sce_seam_clock_fn clock;
    void *clock_data;
} link_tx_caller_t;

/* The operation `tx`, checked at the call.
 * True when the call kept its contract, with `*sce_seam_result` its result.
 * It declares no clause a call checks and no time to return within, so it is never false.
 */
static inline bool link_tx_call_tx(link_tx_caller_t *sce_seam_caller, const link_tx_bytes_frame_max_t *frame, TxResult_t *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {
    (void)sce_seam_fault;
    const TxResult_t result = link_tx_tx(sce_seam_caller->body, sce_seam_caller->world, frame);
    *sce_seam_result = result;
    return true;
}

/* The entries of the seam `link_tx` (docs/adr/0170, the amendment for a C++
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
 * a program that defines LINK_TX_SEAM_ENTRIES before it includes this header: the
 * source that holds the seam's body, or one beside it. */
int link_tx_enter_tx(struct link_tx_caller *sce_seam_caller, const uint8_t *frame, size_t sce_seam_len_frame, uint64_t *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);

#ifdef LINK_TX_SEAM_ENTRIES

/* The entry of the operation `tx`: its checked call, `link_tx_call_tx`, behind types C and C++ spell alike.
 */
int link_tx_enter_tx(struct link_tx_caller *sce_seam_caller, const uint8_t *frame, size_t sce_seam_len_frame, uint64_t *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    const sce_forge_bytes_view_t sce_seam_view_frame = { frame, sce_seam_len_frame };
    const link_tx_bytes_frame_max_t sce_seam_held_frame = link_tx_bytes_frame_max_of(sce_seam_view_frame);
    TxResult_t sce_seam_answer;
    sce_seam_clear(&sce_seam_answer, sizeof(sce_seam_answer));
    if (!link_tx_call_tx(sce_seam_caller, &sce_seam_held_frame, &sce_seam_answer, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    *sce_seam_out = (uint64_t)sce_seam_answer;
    return (int)SCE_SEAM_FAULT_NONE;
}

#endif  /* LINK_TX_SEAM_ENTRIES */

#else  /* SCE_SEAM_CHECKED_CALLS */
#ifdef LINK_TX_SEAM_ENTRIES
#error "LINK_TX_SEAM_ENTRIES asks for the entries of the seam link_tx, and sce/seam_call.h checks a call only where the compiler has a 128-bit integer"
#endif
#endif  /* SCE_SEAM_CHECKED_CALLS */

#ifdef __cplusplus
}
#endif

#endif  /* SCE_C_GENERATED_LINK_TX_H */
