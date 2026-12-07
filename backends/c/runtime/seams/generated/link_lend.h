// SCE-GENERATED — DO NOT EDIT
// source-hash: 159e19b40e15aaaaf2c2e2ee0dcc02a850b80e42449cf2eb6c431fbfd419ea0b
// source: link_lend.scxml
// SCE-MAP: link_lend.scxml:43 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_FORGE_LINK_LEND_H
#define SCE_FORGE_LINK_LEND_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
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
    link_lend_state_t state = { .busy = UINT32_C(0), .first = UINT32_C(0), .slots = { { UINT32_C(0), UINT32_C(0), UINT32_C(0), UINT32_C(0) } }, .generations = { { UINT64_C(0), UINT64_C(0), UINT64_C(0), UINT64_C(0) } } };
    return state;
}

/* `abs` (docs/adr/0170, D3): the abstract state the implementation's state stands
 * for. It reads only fields of the production build. */
link_lend_state_t link_lend_abstract(const link_lend_t *self);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool link_lend_invariant(const link_lend_t *self);

#ifdef __cplusplus
}
#endif

#endif  /* SCE_FORGE_LINK_LEND_H */
