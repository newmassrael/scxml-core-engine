// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The body of the seam `sce:std/clock/monotonic_clock`
// (stdlib/clock/monotonic_clock.scxml), through which the POSIX clock
// (../posix/clock.c) reads the milliseconds a scheduling machine times its
// delays by. It is declared in docs/formal/seams.json and proved by the CBMC
// harness `sce-codegen formal seams` writes from the seam's contracts
// (docs/adr/0170, the amendment of order step 4): each reading takes one sample
// of the world's clock and answers it in milliseconds. It keeps the condition
// that makes the bounded proof a proof of the body (docs/adr/0170, D5): no
// global and no static, no loop, no decision, and no call but the world's.

#include "monotonic_clock_body.h"

uint64_t monotonic_clock_now_ms(monotonic_clock_t *self, monotonic_clock_world_t *world) {
    (void)self;
    monotonic_clock_world_sample(world);
    uint64_t seconds = monotonic_clock_world_read_seconds(world);
    uint64_t nanoseconds = monotonic_clock_world_read_nanoseconds(world);
    return seconds * 1000u + nanoseconds / 1000000u;
}

bool monotonic_clock_invariant(const monotonic_clock_t *self) {
    (void)self;
    return true;
}
