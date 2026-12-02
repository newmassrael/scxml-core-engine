// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The harness docs/adr/0170 D4 generates for the C11 body of `tx`, written
// here by hand: a world of nondeterministic results within its call's
// postcondition, the precondition assumed, the postcondition asserted and each
// outcome covered. Read by CBMC alone, whose built-ins it calls
// (../README.md).

#include "link_tx.h"

// A function named `nondet_` with no body returns any value of its type.
bool nondet_bool(void);
uint8_t nondet_uint8_t(void);

tx_result_t link_tx_world_transmit(link_tx_world_t *world, const uint8_t bytes[LINK_TX_MAX_FRAME]) {
    tx_result_t result = nondet_bool() ? TX_RESULT_SENT : TX_RESULT_DROPPED;
    if (result == TX_RESULT_SENT) {
        for (size_t i = 0; i < LINK_TX_MAX_FRAME; i++) {
            world->sent[i] = bytes[i];
        }
    }
    return result;
}

void link_tx_harness(void) {
    link_tx_t link = {.open = nondet_bool()};
    __CPROVER_assume(link.open);
    link_tx_world_t world;
    uint8_t frame[LINK_TX_MAX_FRAME];
    uint8_t before[LINK_TX_MAX_FRAME];
    for (size_t i = 0; i < LINK_TX_MAX_FRAME; i++) {
        world.sent[i] = nondet_uint8_t();
        frame[i] = nondet_uint8_t();
        before[i] = world.sent[i];
    }
    tx_result_t result = link_tx_tx(&link, &world, frame);
    __CPROVER_cover(result == TX_RESULT_SENT);
    __CPROVER_cover(result == TX_RESULT_DROPPED);
    for (size_t i = 0; i < LINK_TX_MAX_FRAME; i++) {
        __CPROVER_assert(result == TX_RESULT_SENT ? world.sent[i] == frame[i] : world.sent[i] == before[i],
                         "the postcondition of tx");
    }
}
