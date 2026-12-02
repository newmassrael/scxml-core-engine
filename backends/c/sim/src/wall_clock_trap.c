/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * The link-time clock of a program the simulation host runs (docs/adr/0178, D4,
 * as its amendment A10 says): reading it ends the run. Every machine of the host
 * reads the host's clock, so a machine that reads this one was started on the
 * wall clock, and its run would be a function of the machine it ran on. The run
 * going on is ended as `wall_clock`, its schedule written whole through its
 * writer, and the process stops, as the test-only `no_wall_clock.c` stops it, so
 * the read never returns a time.
 *
 * Linked in place of the POSIX `_sce_clock_now_ms` (runtime/posix/clock.c): a
 * program that links the host's library links this object and states that it
 * provides the clock (`sce_c_link_runtime(<target> PROVIDES clock)`).
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#include "sce/clock.h"
#include "sce/sim.h"

uint64_t _sce_clock_now_ms(void) {
    if (!sce_sim_wall_clock_read()) {
        (void)fputs("a machine read the wall clock, and no run of the simulation host was going on to end: start "
                    "it on sce_clock_following(sce_sim_clock(&sim))\n",
                    stderr);
    }
    abort();
}
