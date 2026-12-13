// SCE-GENERATED — DO NOT EDIT
// source-hash: 159e19b40e15aaaaf2c2e2ee0dcc02a850b80e42449cf2eb6c431fbfd419ea0b
// source: link_lend.scxml
// SCE-MAP: link_lend.scxml:43 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_LINK_LEND_H
#define SCE_C_GENERATED_LINK_LEND_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include "sce/seam_call.h"
#include "lend_outcome.h"
#include "init_outcome.h"
#include "lend_completion.h"

#ifdef __cplusplus
extern "C" {
#endif

/* A `list<uint32>[4..4]`: its 4 elements held in a struct, so it is passed and returned as one value. */
typedef struct {
    uint32_t items[4];
} link_lend_uint32_array_4_t;

/* A `list<uint64>[4..4]`: its 4 elements held in a struct, so it is passed and returned as one value. */
typedef struct {
    uint64_t items[4];
} link_lend_uint64_array_4_t;

/* The world below the seam `link_lend` (docs/adr/0170, D1 and D2): the calls an
 * implementation makes, each a precondition it keeps and a postcondition it may
 * assume. A deployment completes `struct link_lend_world` and defines each call, an
 * adapter to its stack below the seam.
 *
 * The world state its contracts read:
 * - `accepting`, `bool`, initially `false`.
 * - `frames`, `uint64`, initially `0`.
 * - `sent_slot`, `uint32`, initially `0`.
 * - `sent_generation`, `uint64`, initially `0`.
 * - `sent_length`, `uint32`, initially `0`.
 * - `finished_slot`, `uint32`, initially `0`.
 * - `finished_generation`, `uint64`, initially `0`.
 * - `returned`, `uint64`, initially `0`.
 * - `returned_slot`, `uint32`, initially `0`.
 * - `returned_generation`, `uint64`, initially `0`.
 */
typedef struct link_lend_world link_lend_world_t;

/* The world call `accepts`.
 *
 * Ensures `accepting === result`.
 */
bool link_lend_world_accepts(link_lend_world_t *world);

/* The world call `transmit`.
 *
 * Ensures `result === lend_outcome.refused ? frames === old(frames) : frames === old(frames) + 1`.
 * Ensures `result === lend_outcome.refused ? sent_slot === old(sent_slot) && sent_generation === old(sent_generation) && sent_length === old(sent_length) : sent_slot === slot && sent_generation === generation && sent_length === length`.
 * Ensures `result === lend_outcome.held ? finished_slot === old(finished_slot) && finished_generation === old(finished_generation) : finished_slot === slot && finished_generation === generation`.
 */
LendOutcome_t link_lend_world_transmit(link_lend_world_t *world, uint32_t slot, uint64_t generation, uint32_t length);

/* The world call `finished`.
 *
 * Ensures `result === lend_outcome.held ? finished_slot === old(finished_slot) && finished_generation === old(finished_generation) : finished_slot === slot && finished_generation === generation`.
 */
LendOutcome_t link_lend_world_finished(link_lend_world_t *world, uint32_t slot, uint64_t generation);

/* The world call `tx_complete`.
 *
 * Requires `finished_slot === slot && finished_generation === generation`.
 *
 * Ensures `returned === old(returned) + 1`.
 * Ensures `returned_slot === slot && returned_generation === generation`.
 */
void link_lend_world_tx_complete(link_lend_world_t *world, uint32_t slot, uint64_t generation);

/* The implementation of the seam `link_lend` (docs/adr/0170, D1 and D2), which a
 * deployment completes as `struct link_lend`: its fields are handles, NULL for none,
 * fixed arrays of them and values of the abstract state's bounded types. */
typedef struct link_lend link_lend_t;

/* The initialisation: its success with the implementation's state made in `*self`, whose abstraction is `link_lend_initial_state()`, or the declared failure the world refused it with, `*self` made of nothing.
 *
 * Fails with `refused`, a declared failure the caller handles.
 */
InitOutcome_t link_lend_init(link_lend_t *self, link_lend_world_t *world);

/* The operation `ready`.
 *
 * Ensures `result === (world.accepting && busy < 4)`.
 */
bool link_lend_ready(link_lend_t *self, link_lend_world_t *world);

/* The operation `holds`.
 *
 * Ensures `result === (busy > 0)`.
 */
bool link_lend_holds(link_lend_t *self, link_lend_world_t *world);

/* The operation `take`.
 *
 * Requires `busy < 4`.
 *
 * Ensures `result === lend_outcome.refused ? world.frames === old(world.frames) : world.frames === old(world.frames) + 1`.
 * Ensures `result === lend_outcome.refused ? world.sent_slot === old(world.sent_slot) && world.sent_generation === old(world.sent_generation) && world.sent_length === old(world.sent_length) : world.sent_slot === slot && world.sent_generation === generation && world.sent_length === length`.
 * Ensures `result === lend_outcome.held ? world.finished_slot === old(world.finished_slot) && world.finished_generation === old(world.finished_generation) : world.finished_slot === slot && world.finished_generation === generation`.
 * Ensures `result === lend_outcome.held ? world.returned === old(world.returned) && world.returned_slot === old(world.returned_slot) && world.returned_generation === old(world.returned_generation) : world.returned === old(world.returned) + 1 && world.returned_slot === slot && world.returned_generation === generation`.
 * Ensures `result === lend_outcome.held ? busy === old(busy) + 1 : busy === old(busy)`.
 * Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 0 ? slots[0] === slot : slots[0] === old(slots[0])`.
 * Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 1 ? slots[1] === slot : slots[1] === old(slots[1])`.
 * Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 2 ? slots[2] === slot : slots[2] === old(slots[2])`.
 * Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 3 ? slots[3] === slot : slots[3] === old(slots[3])`.
 * Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 0 ? generations[0] === generation : generations[0] === old(generations[0])`.
 * Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 1 ? generations[1] === generation : generations[1] === old(generations[1])`.
 * Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 2 ? generations[2] === generation : generations[2] === old(generations[2])`.
 * Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 3 ? generations[3] === generation : generations[3] === old(generations[3])`.
 */
LendOutcome_t link_lend_take(link_lend_t *self, link_lend_world_t *world, uint32_t slot, uint64_t generation, uint32_t length);

/* The operation `complete`.
 *
 * Requires `busy > 0`.
 *
 * Ensures `result.slot === old(slots[first]) && result.generation === old(generations[first])`.
 * Ensures `result.outcome === lend_outcome.held ? busy === old(busy) && first === old(first) : busy === old(busy) - 1 && first === (old(first) + 1) % 4`.
 * Ensures `result.outcome === lend_outcome.held ? world.finished_slot === old(world.finished_slot) && world.finished_generation === old(world.finished_generation) : world.finished_slot === result.slot && world.finished_generation === result.generation`.
 * Ensures `result.outcome === lend_outcome.held ? world.returned === old(world.returned) && world.returned_slot === old(world.returned_slot) && world.returned_generation === old(world.returned_generation) : world.returned === old(world.returned) + 1 && world.returned_slot === result.slot && world.returned_generation === result.generation`.
 */
LendCompletionPayload_t link_lend_complete(link_lend_t *self, link_lend_world_t *world);

/* The abstract state of the seam `link_lend` (docs/adr/0170, D1), what its
 * contracts read of an implementation's state:
 * - `busy`, `uint32`, initially `0`.
 * - `first`, `uint32`, initially `0`.
 * - `slots`, `list<uint32>[4..4]`, initially `0, 0, 0, 0`.
 * - `generations`, `list<uint64>[4..4]`, initially `0, 0, 0, 0`.
 */
typedef struct link_lend_state {
    uint32_t busy;
    uint32_t first;
    link_lend_uint32_array_4_t slots;
    link_lend_uint64_array_4_t generations;
} link_lend_state_t;

/* The abstract state before the first operation, each field's `initial`. */
static inline link_lend_state_t link_lend_initial_state(void) {
    link_lend_state_t state;
    memset(&state, 0, sizeof(state));
    state.busy = UINT32_C(0);
    state.first = UINT32_C(0);
    state.slots.items[0] = UINT32_C(0);
    state.slots.items[1] = UINT32_C(0);
    state.slots.items[2] = UINT32_C(0);
    state.slots.items[3] = UINT32_C(0);
    state.generations.items[0] = UINT64_C(0);
    state.generations.items[1] = UINT64_C(0);
    state.generations.items[2] = UINT64_C(0);
    state.generations.items[3] = UINT64_C(0);
    return state;
}

/* `abs` (docs/adr/0170, D3): the abstract state the implementation's state stands
 * for. It reads only fields of the production build. */
link_lend_state_t link_lend_abstract(const link_lend_t *self);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool link_lend_invariant(const link_lend_t *self);

#ifdef SCE_SEAM_CHECKED_CALLS

/* The checked caller of the seam `link_lend` (docs/adr/0170, the amendment of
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
typedef struct link_lend_caller {
    link_lend_t *body;
    link_lend_world_t *world;
    sce_seam_clock_fn clock;
    void *clock_data;
} link_lend_caller_t;

/* The operation `ready`, checked at the call.
 * True when the call kept its contract, with `*sce_seam_result` its result.
 * It declares no clause a call checks and no time to return within, so it is never false.
 */
static inline bool link_lend_call_ready(link_lend_caller_t *sce_seam_caller, bool *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {
    (void)sce_seam_fault;
    const bool result = link_lend_ready(sce_seam_caller->body, sce_seam_caller->world);
    *sce_seam_result = result;
    return true;
}

/* The operation `holds`, checked at the call.
 * True when the call kept its contract, with `*sce_seam_result` its result.
 * It declares no clause a call checks and no time to return within, so it is never false.
 */
static inline bool link_lend_call_holds(link_lend_caller_t *sce_seam_caller, bool *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {
    (void)sce_seam_fault;
    const bool result = link_lend_holds(sce_seam_caller->body, sce_seam_caller->world);
    *sce_seam_result = result;
    return true;
}

/* The operation `take`, checked at the call.
 * True when the call kept its contract, with `*sce_seam_result` its result.
 * It declares no clause a call checks and no time to return within, so it is never false.
 */
static inline bool link_lend_call_take(link_lend_caller_t *sce_seam_caller, uint32_t slot, uint64_t generation, uint32_t length, LendOutcome_t *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {
    (void)sce_seam_fault;
    const LendOutcome_t result = link_lend_take(sce_seam_caller->body, sce_seam_caller->world, slot, generation, length);
    *sce_seam_result = result;
    return true;
}

/* The operation `complete`, checked at the call.
 * True when the call kept its contract, with `*sce_seam_result` its result.
 * It declares no clause a call checks and no time to return within, so it is never false.
 */
static inline bool link_lend_call_complete(link_lend_caller_t *sce_seam_caller, LendCompletionPayload_t *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {
    (void)sce_seam_fault;
    const LendCompletionPayload_t result = link_lend_complete(sce_seam_caller->body, sce_seam_caller->world);
    *sce_seam_result = result;
    return true;
}

/* The entries of the seam `link_lend` (docs/adr/0170, the amendment for a C++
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
 * a program that defines LINK_LEND_SEAM_ENTRIES before it includes this header: the
 * source that holds the seam's body, or one beside it. */
int link_lend_enter_ready(struct link_lend_caller *sce_seam_caller, bool *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);
int link_lend_enter_holds(struct link_lend_caller *sce_seam_caller, bool *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);
int link_lend_enter_take(struct link_lend_caller *sce_seam_caller, uint32_t slot, uint64_t generation, uint32_t length, uint64_t *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);
int link_lend_enter_complete(struct link_lend_caller *sce_seam_caller, uint64_t *sce_seam_out_outcome, uint32_t *sce_seam_out_slot, uint64_t *sce_seam_out_generation, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);

#ifdef LINK_LEND_SEAM_ENTRIES

/* The entry of the operation `ready`: its checked call, `link_lend_call_ready`, behind types C and C++ spell alike.
 */
int link_lend_enter_ready(struct link_lend_caller *sce_seam_caller, bool *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    bool sce_seam_answer;
    sce_seam_clear(&sce_seam_answer, sizeof(sce_seam_answer));
    if (!link_lend_call_ready(sce_seam_caller, &sce_seam_answer, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    *sce_seam_out = sce_seam_answer;
    return (int)SCE_SEAM_FAULT_NONE;
}

/* The entry of the operation `holds`: its checked call, `link_lend_call_holds`, behind types C and C++ spell alike.
 */
int link_lend_enter_holds(struct link_lend_caller *sce_seam_caller, bool *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    bool sce_seam_answer;
    sce_seam_clear(&sce_seam_answer, sizeof(sce_seam_answer));
    if (!link_lend_call_holds(sce_seam_caller, &sce_seam_answer, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    *sce_seam_out = sce_seam_answer;
    return (int)SCE_SEAM_FAULT_NONE;
}

/* The entry of the operation `take`: its checked call, `link_lend_call_take`, behind types C and C++ spell alike.
 */
int link_lend_enter_take(struct link_lend_caller *sce_seam_caller, uint32_t slot, uint64_t generation, uint32_t length, uint64_t *sce_seam_out, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    LendOutcome_t sce_seam_answer;
    sce_seam_clear(&sce_seam_answer, sizeof(sce_seam_answer));
    if (!link_lend_call_take(sce_seam_caller, slot, generation, length, &sce_seam_answer, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    *sce_seam_out = (uint64_t)sce_seam_answer;
    return (int)SCE_SEAM_FAULT_NONE;
}

/* The entry of the operation `complete`: its checked call, `link_lend_call_complete`, behind types C and C++ spell alike.
 */
int link_lend_enter_complete(struct link_lend_caller *sce_seam_caller, uint64_t *sce_seam_out_outcome, uint32_t *sce_seam_out_slot, uint64_t *sce_seam_out_generation, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    LendCompletionPayload_t sce_seam_answer;
    sce_seam_clear(&sce_seam_answer, sizeof(sce_seam_answer));
    if (!link_lend_call_complete(sce_seam_caller, &sce_seam_answer, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    *sce_seam_out_outcome = (uint64_t)sce_seam_answer.outcome;
    *sce_seam_out_slot = sce_seam_answer.slot;
    *sce_seam_out_generation = sce_seam_answer.generation;
    return (int)SCE_SEAM_FAULT_NONE;
}

#endif  /* LINK_LEND_SEAM_ENTRIES */

#else  /* SCE_SEAM_CHECKED_CALLS */
#ifdef LINK_LEND_SEAM_ENTRIES
#error "LINK_LEND_SEAM_ENTRIES asks for the entries of the seam link_lend, and sce/seam_call.h checks a call only where the compiler has a 128-bit integer"
#endif
#endif  /* SCE_SEAM_CHECKED_CALLS */

#ifdef __cplusplus
}
#endif

#endif  /* SCE_C_GENERATED_LINK_LEND_H */
