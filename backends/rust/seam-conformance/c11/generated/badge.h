// SCE-GENERATED — DO NOT EDIT
// source-hash: 8b84c1e3e26814ef0eb10e61b45a303b2c35e5a8a521bf83e088a00a59f7bf58
// source: badge.scxml
// SCE-MAP: badge.scxml:18 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_BADGE_H
#define SCE_C_GENERATED_BADGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include "sce/seam_call.h"

#ifdef __cplusplus
extern "C" {
#endif

#ifndef SCE_STATIC_STRING_8
#define SCE_STATIC_STRING_8
/* SCE Accepted Subset §2.15: a `string` of at most 8 UTF-8 bytes. */
typedef struct {
    char data[8 + 1];
} sce_static_string_8_t;

static inline sce_static_string_8_t sce_static_string_8_of(const char *text) {
    sce_static_string_8_t value = { { 0 } };
    for (size_t i = 0; i < 8u && text[i] != '\0'; ++i) {
        value.data[i] = text[i];
    }
    return value;
}
#endif

/* The world below the seam `badge` (docs/adr/0170, D1 and D2): the calls an
 * implementation makes, each a precondition it keeps and a postcondition it may
 * assume. A deployment completes `struct badge_world` and defines each call, an
 * adapter to its stack below the seam.
 *
 * The world state its contracts read:
 * - `shown`, `string[8]`, initially empty.
 */
typedef struct badge_world badge_world_t;

/* The world call `show`.
 *
 * Ensures `shown === text`.
 */
void badge_world_show(badge_world_t *world, const sce_static_string_8_t *text);

/* The implementation of the seam `badge` (docs/adr/0170, D1 and D2), which a
 * deployment completes as `struct badge`: its fields are handles, NULL for none,
 * fixed arrays of them and values of the abstract state's bounded types. */
typedef struct badge badge_t;

/* The operation `issue`.
 *
 * Requires `len(name) > 0`.
 *
 * Ensures `holder === name && world.shown === name`.
 */
void badge_issue(badge_t *self, badge_world_t *world, const sce_static_string_8_t *name);

/* The operation `read`.
 *
 * Ensures `result === old(holder)`.
 */
sce_static_string_8_t badge_read(badge_t *self, badge_world_t *world);

/* The abstract state of the seam `badge` (docs/adr/0170, D1), what its
 * contracts read of an implementation's state:
 * - `holder`, `string[8]`, initially empty.
 */
typedef struct badge_state {
    sce_static_string_8_t holder;
} badge_state_t;

/* The abstract state before the first operation, each field's `initial`. */
static inline badge_state_t badge_initial_state(void) {
    badge_state_t state;
    memset(&state, 0, sizeof(state));
    return state;
}

/* `abs` (docs/adr/0170, D3): the abstract state the implementation's state stands
 * for. It reads only fields of the production build. */
badge_state_t badge_abstract(const badge_t *self);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool badge_invariant(const badge_t *self);

#ifdef SCE_SEAM_CHECKED_CALLS

/* The checked caller of the seam `badge` (docs/adr/0170, the amendment of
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
typedef struct badge_caller {
    badge_t *body;
    badge_world_t *world;
    sce_seam_clock_fn clock;
    void *clock_data;
} badge_caller_t;

/* The operation `issue`, checked at the call.
 * True when the call kept its contract.
 * False, with `*sce_seam_fault` the breach,
 * when a clause that reads only its parameters and its result did not hold.
 */
static inline bool badge_call_issue(badge_caller_t *sce_seam_caller, const sce_static_string_8_t *name, sce_seam_fault_t *sce_seam_fault) {
    bool sce_seam_defined = true;
    if (!(((sce_seam_int_t)(sce_seam_text(((*name)).data, sizeof (((*name)).data) - 1u)).len) > ((sce_seam_int_t)0ULL)) || !sce_seam_defined) {
        return sce_seam_contract_fault(sce_seam_fault, "badge", "issue", "requires len(name) > 0");
    }
    badge_issue(sce_seam_caller->body, sce_seam_caller->world, name);
    return true;
}

/* The operation `read`, checked at the call.
 * True when the call kept its contract, with `*sce_seam_result` its result.
 * It declares no clause a call checks and no time to return within, so it is never false.
 */
static inline bool badge_call_read(badge_caller_t *sce_seam_caller, sce_static_string_8_t *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {
    (void)sce_seam_fault;
    const sce_static_string_8_t result = badge_read(sce_seam_caller->body, sce_seam_caller->world);
    *sce_seam_result = result;
    return true;
}

/* The entries of the seam `badge` (docs/adr/0170, the amendment for a C++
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
 * a program that defines BADGE_SEAM_ENTRIES before it includes this header: the
 * source that holds the seam's body, or one beside it. */
int badge_enter_issue(struct badge_caller *sce_seam_caller, const char *name, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);
int badge_enter_read(struct badge_caller *sce_seam_caller, char *sce_seam_out, size_t sce_seam_outcap, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);

#ifdef BADGE_SEAM_ENTRIES

/* The entry of the operation `issue`: its checked call, `badge_call_issue`, behind types C and C++ spell alike.
 */
int badge_enter_issue(struct badge_caller *sce_seam_caller, const char *name, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    const sce_static_string_8_t sce_seam_held_name = sce_static_string_8_of(name);
    if (!badge_call_issue(sce_seam_caller, &sce_seam_held_name, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    return (int)SCE_SEAM_FAULT_NONE;
}

/* The entry of the operation `read`: its checked call, `badge_call_read`, behind types C and C++ spell alike.
 */
int badge_enter_read(struct badge_caller *sce_seam_caller, char *sce_seam_out, size_t sce_seam_outcap, const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us) {
    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };
    sce_static_string_8_t sce_seam_answer;
    sce_seam_clear(&sce_seam_answer, sizeof(sce_seam_answer));
    if (!badge_call_read(sce_seam_caller, &sce_seam_answer, &sce_seam_fault)) {
        *sce_seam_clause = sce_seam_fault.clause;
        *sce_seam_within_us = sce_seam_fault.within_us;
        *sce_seam_took_us = sce_seam_fault.took_us;
        return (int)sce_seam_fault.kind;
    }
    sce_seam_copy_text(sce_seam_out, sce_seam_outcap, sce_seam_answer.data, sizeof(sce_seam_answer.data) - 1u);
    return (int)SCE_SEAM_FAULT_NONE;
}

#endif  /* BADGE_SEAM_ENTRIES */

#else  /* SCE_SEAM_CHECKED_CALLS */
#ifdef BADGE_SEAM_ENTRIES
#error "BADGE_SEAM_ENTRIES asks for the entries of the seam badge, and sce/seam_call.h checks a call only where the compiler has a 128-bit integer"
#endif
#endif  /* SCE_SEAM_CHECKED_CALLS */

#ifdef __cplusplus
}
#endif

#endif  /* SCE_C_GENERATED_BADGE_H */
