// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C11 body of the seam ../documents/dispenser.scxml, the one the crate
// beside it gives in Rust (../src/cup_dispenser.rs): it keeps nothing between
// two calls and hands each operation to the world below the seam. `dispense`
// answers what the hopper released, which the world's contract keeps at most
// what was wanted, as the operation's postcondition asks, and `announce` shows
// the label it was given.

#include "cup_dispenser.h"

uint16_t dispenser_dispense(dispenser_t *self, dispenser_world_t *world, uint16_t wanted) {
    (void)self;
    return dispenser_world_release(world, wanted);
}

void dispenser_announce(dispenser_t *self, dispenser_world_t *world, const dispenser_string_label_max_t *name) {
    (void)self;
    dispenser_world_show(world, name);
}

bool dispenser_invariant(const dispenser_t *self) {
    (void)self;
    return true;
}
