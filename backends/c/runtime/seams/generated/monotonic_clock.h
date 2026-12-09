// SCE-GENERATED — DO NOT EDIT
// source-hash: ae387d7838c8e413027ada5056a0fe89872c72642a0f9a556c854baecfdca479
// source: monotonic_clock.scxml
// SCE-MAP: monotonic_clock.scxml:17 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_MONOTONIC_CLOCK_H
#define SCE_C_GENERATED_MONOTONIC_CLOCK_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "sce/seam_call.h"

#ifdef __cplusplus
extern "C" {
#endif

/* The world below the seam `monotonic_clock` (docs/adr/0170, D1 and D2): the calls an
 * implementation makes, each a precondition it keeps and a postcondition it may
 * assume. A deployment completes `struct monotonic_clock_world` and defines each call, an
 * adapter to its stack below the seam.
 *
 * The world state its contracts read:
 * - `seconds`, `uint32`, initially `0`.
 * - `nanoseconds`, `uint32`, initially `0`.
 * - `samples`, `uint32`, initially `0`.
 */
typedef struct monotonic_clock_world monotonic_clock_world_t;

/* The world call `sample`.
 *
 * Ensures `samples === old(samples) + 1`.
 * Ensures `nanoseconds < 1000000000`.
 * Ensures `seconds * 1000000000 + nanoseconds >= old(seconds) * 1000000000 + old(nanoseconds)`.
 */
void monotonic_clock_world_sample(monotonic_clock_world_t *world);

/* The world call `read_seconds`.
 *
 * Ensures `result === seconds && seconds === old(seconds)`.
 */
uint32_t monotonic_clock_world_read_seconds(monotonic_clock_world_t *world);

/* The world call `read_nanoseconds`.
 *
 * Ensures `result === nanoseconds && nanoseconds === old(nanoseconds)`.
 */
uint32_t monotonic_clock_world_read_nanoseconds(monotonic_clock_world_t *world);

/* The implementation of the seam `monotonic_clock` (docs/adr/0170, D1 and D2), which a
 * deployment completes as `struct monotonic_clock`: its fields are handles, NULL for none,
 * fixed arrays of them and values of the abstract state's bounded types. */
typedef struct monotonic_clock monotonic_clock_t;

/* The operation `now_ms`.
 *
 * Ensures `world.samples === old(world.samples) + 1`.
 * Ensures `result === world.seconds * 1000 + world.nanoseconds / 1000000`.
 */
uint64_t monotonic_clock_now_ms(monotonic_clock_t *self, monotonic_clock_world_t *world);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool monotonic_clock_invariant(const monotonic_clock_t *self);

#ifdef SCE_SEAM_CHECKED_CALLS

/* The checked caller of the seam `monotonic_clock` (docs/adr/0170, the amendment of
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
typedef struct monotonic_clock_caller {
    monotonic_clock_t *body;
    monotonic_clock_world_t *world;
    sce_seam_clock_fn clock;
    void *clock_data;
} monotonic_clock_caller_t;

/* The operation `now_ms`, checked at the call.
 * True when the call kept its contract, with `*sce_seam_result` its result.
 * It declares no clause a call checks and no time to return within, so it is never false.
 */
static inline bool monotonic_clock_call_now_ms(monotonic_clock_caller_t *sce_seam_caller, uint64_t *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {
    (void)sce_seam_fault;
    const uint64_t result = monotonic_clock_now_ms(sce_seam_caller->body, sce_seam_caller->world);
    *sce_seam_result = result;
    return true;
}

/* The entries of the seam `monotonic_clock` (docs/adr/0170, the amendment for a C++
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
 * a program that defines MONOTONIC_CLOCK_SEAM_ENTRIES before it includes this header: the
 * source that holds the seam's body, or one beside it. */
int monotonic_clock_enter_now_ms(struct monotonic_clock_caller *sce_seam_caller, uint64_t *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);

#ifdef MONOTONIC_CLOCK_SEAM_ENTRIES

/* The entry of the operation `now_ms`: its checked call, `monotonic_clock_call_now_ms`, behind types C and C++ spell alike.
 */
int monotonic_clock_enter_now_ms(struct monotonic_clock_caller *sce_seam_caller, uint64_t *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    uint64_t sce_seam_answer;
    sce_seam_clear(&sce_seam_answer, sizeof(sce_seam_answer));
    if (!monotonic_clock_call_now_ms(sce_seam_caller, &sce_seam_answer, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    *sce_seam_out = sce_seam_answer;
    return (int)SCE_SEAM_FAULT_NONE;
}

#endif  /* MONOTONIC_CLOCK_SEAM_ENTRIES */

#else  /* SCE_SEAM_CHECKED_CALLS */
#ifdef MONOTONIC_CLOCK_SEAM_ENTRIES
#error "MONOTONIC_CLOCK_SEAM_ENTRIES asks for the entries of the seam monotonic_clock, and sce/seam_call.h checks a call only where the compiler has a 128-bit integer"
#endif
#endif  /* SCE_SEAM_CHECKED_CALLS */

#ifdef __cplusplus
}
#endif

#endif  /* SCE_C_GENERATED_MONOTONIC_CLOCK_H */
