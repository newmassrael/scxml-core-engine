// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C11 body of the seam `documents/badge.scxml`, the counterpart of the Rust
// body `IssuedBadge` (src/badge_bodies.rs): it holds the name it is given and
// hands the world's display the name it holds, and answers that name when it is
// read. It is declared in docs/formal/seams.json and proved by the CBMC harness
// `sce-codegen formal seams` writes from the seam's contracts (docs/adr/0170,
// the amendment for a C11 body that holds a text). It keeps the condition that
// makes the bounded proof a proof of the body (docs/adr/0170, D5): a field of the
// seam's types, no loop, no decision, and no call but the world's; a text is
// copied whole, its buffer with it. Its state stands for the abstract state as
// it is, so the abstraction is a copy of the field; the harness holds the text
// the abstraction answers to its type, so the invariant needs nothing more.

#include "badge_body.h"

void badge_issue(badge_t *self, badge_world_t *world, const sce_static_string_8_t *name) {
    self->holder = *name;
    badge_world_show(world, &self->holder);
}

sce_static_string_8_t badge_read(badge_t *self, badge_world_t *world) {
    (void)world;
    return self->holder;
}

badge_state_t badge_abstract(const badge_t *self) {
    badge_state_t state;
    state.holder = self->holder;
    return state;
}

bool badge_invariant(const badge_t *self) {
    (void)self;
    return true;
}
