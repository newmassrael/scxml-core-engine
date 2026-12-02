// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C11 half of the fixture that confirms, on the pinned CBMC, each feature
// the harnesses of a seam use (docs/adr/0170, D4 and D5, order step 2): a
// miniature of the seam `link_tx` (stdlib/link/link_tx.scxml) as a C11 body
// and its world's call. ../README.md gives the commands and what each must
// print.

#ifndef SCE_SEAM_TOOLS_LINK_TX_H
#define SCE_SEAM_TOOLS_LINK_TX_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// The longest frame: a constant, so the copy's loop has a constant bound.
#define LINK_TX_MAX_FRAME 4u

typedef enum { TX_RESULT_SENT, TX_RESULT_DROPPED } tx_result_t;

// The world state: the bytes the world last sent.
typedef struct {
    uint8_t sent[LINK_TX_MAX_FRAME];
} link_tx_world_t;

// The state of the body.
typedef struct {
    bool open;
} link_tx_t;

// The world's call: send `bytes`, or drop them. A deployment defines it; here
// the harness does.
tx_result_t link_tx_world_transmit(link_tx_world_t *world, const uint8_t bytes[LINK_TX_MAX_FRAME]);

// The operation `tx`: stage the frame and hand it to the world.
tx_result_t link_tx_tx(link_tx_t *self, link_tx_world_t *world, const uint8_t frame[LINK_TX_MAX_FRAME]);

#endif  // SCE_SEAM_TOOLS_LINK_TX_H
