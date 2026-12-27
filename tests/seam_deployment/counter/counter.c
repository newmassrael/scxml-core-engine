// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C11 body of the seam documents/counter.scxml, which ../seams.json declares: the
// display is handed the count the body holds. It runs in the counter, a device beside
// the server, whose program is no part of this fixture.

#include "counter_body.h"

void counter_keep(counter_t *self, counter_world_t *world, uint16_t count) {
    self->held = count;
    counter_world_show(world, self->held);
}

uint16_t counter_read(counter_t *self, counter_world_t *world) {
    (void)world;
    return self->held;
}

counter_state_t counter_abstract(const counter_t *self) {
    counter_state_t state;
    state.held = self->held;
    return state;
}

bool counter_invariant(const counter_t *self) {
    (void)self;
    return true;
}
