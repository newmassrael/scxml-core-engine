// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The loopback lending body of the seam `sce:std/link/link_lend`
// (stdlib/link/link_lend.scxml) in C11, the counterpart of the Rust body
// `LoopbackLinkLend` (backends/rust/link-runtime/src/link_lend_bodies.rs): a
// range the world answers `held` is kept in a ring, oldest first, and its
// slot returns to the pool when a later `complete` finds the world done with
// it; a range the world is done with at once returns at once. It is declared
// in docs/formal/seams.json and proved by the CBMC harness
// `sce-codegen formal seams` writes from the seam's contracts (docs/adr/0170,
// the amendment in order step 5). It keeps the condition that makes the
// bounded proof a proof of the body (docs/adr/0170, D5): fields of the seam's
// types, no loop, decisions on the world's answers alone, and no call but the
// world's. Its fields are the abstract state, so the abstraction copies them,
// and the invariant bounds the ring.

#include "link_lend_loopback.h"

InitOutcome_t link_lend_init(link_lend_t *self, link_lend_world_t *world) {
    (void)world;
    self->busy = 0u;
    self->first = 0u;
    self->slots = (link_lend_uint32_array_4_t){{0u, 0u, 0u, 0u}};
    self->generations = (link_lend_uint64_array_4_t){{0u, 0u, 0u, 0u}};
    return INIT_OUTCOME_READY;
}

bool link_lend_ready(link_lend_t *self, link_lend_world_t *world) {
    return link_lend_world_accepts(world) && self->busy < LINK_LEND_RING;
}

bool link_lend_holds(link_lend_t *self, link_lend_world_t *world) {
    (void)world;
    return self->busy > 0u;
}

LendOutcome_t link_lend_take(link_lend_t *self, link_lend_world_t *world, uint32_t slot, uint64_t generation,
                             uint32_t length) {
    LendOutcome_t outcome = link_lend_world_transmit(world, slot, generation, length);
    if (outcome == LEND_OUTCOME_HELD) {
        uint32_t at = (self->first + self->busy) % LINK_LEND_RING;
        self->slots.items[at] = slot;
        self->generations.items[at] = generation;
        self->busy += 1u;
    } else {
        link_lend_world_tx_complete(world, slot, generation);
    }
    return outcome;
}

LendCompletionPayload_t link_lend_complete(link_lend_t *self, link_lend_world_t *world) {
    uint32_t slot = self->slots.items[self->first];
    uint64_t generation = self->generations.items[self->first];
    LendOutcome_t outcome = link_lend_world_finished(world, slot, generation);
    LendCompletionPayload_t completion;
    if (outcome != LEND_OUTCOME_HELD) {
        link_lend_world_tx_complete(world, slot, generation);
        self->first = (self->first + 1u) % LINK_LEND_RING;
        self->busy -= 1u;
    }
    completion.outcome = outcome;
    completion.slot = slot;
    completion.generation = generation;
    return completion;
}

link_lend_state_t link_lend_abstract(const link_lend_t *self) {
    link_lend_state_t state;
    state.busy = self->busy;
    state.first = self->first;
    state.slots = self->slots;
    state.generations = self->generations;
    return state;
}

bool link_lend_invariant(const link_lend_t *self) {
    return self->first < LINK_LEND_RING && self->busy <= LINK_LEND_RING;
}
