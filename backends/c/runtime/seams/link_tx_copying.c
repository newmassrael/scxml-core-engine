// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The copying body of the seam `sce:std/link/link_tx`
// (stdlib/link/link_tx.scxml) in C11, the counterpart of the Rust body
// `CopyingLinkTx` (backends/rust/link-runtime/src/link_tx_bodies.rs): it stages
// a copy of the frame in a buffer of its own and hands the world the copy, so
// the caller's frame is free again whatever the world does with what it was
// handed. It is declared in docs/formal/seams.json and proved by the CBMC
// harness `sce-codegen formal seams` writes from the seam's contracts
// (docs/adr/0170, the amendment of order step 4): its init makes the initial
// abstract state, and its `tx` answers `sent` exactly when the world sent the
// frame, whose count of frames sent then moves by one. It keeps the condition
// that makes the bounded proof a proof of the body (docs/adr/0170, D5): fields
// of the seam's types, no loop, no decision, and no call but the world's. Its
// state stands for the abstract state `open`, which no operation of the seam
// closes, so the abstraction is the initial state.

#include "link_tx_copying.h"

InitOutcome_t link_tx_init(link_tx_t *self, link_tx_world_t *world) {
    (void)world;
    self->staged.len = 0u;
    return INIT_OUTCOME_READY;
}

TxResult_t link_tx_tx(link_tx_t *self, link_tx_world_t *world, const link_tx_bytes_frame_max_t *frame) {
    self->staged = *frame;
    return link_tx_world_transmit(world, &self->staged);
}

link_tx_state_t link_tx_abstract(const link_tx_t *self) {
    (void)self;
    return link_tx_initial_state();
}

bool link_tx_invariant(const link_tx_t *self) {
    return self->staged.len <= sizeof self->staged.data;
}
