// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// §scxml-6.2 — host-side default for `_sce_clock_now_ms`.
//
// The C11 backend's delayed-`<send>` codegen emits an `extern uint64_t
// _sce_clock_now_ms(void)` declaration into every fixture whose model
// carries `needs_event_scheduler=true` (analyzer.rs sets the flag when
// any `<send delay>` / `<send delayexpr>` / `<cancel>` action is
// reachable). Without a definition, the linker rejects the fixture; on
// the runtime side, returning a fake constant would freeze the schedule
// and silently mis-fire safety-net timeouts.
//
// This translation unit supplies the POSIX-host implementation: monotonic
// milliseconds since some unspecified epoch via
// `clock_gettime(CLOCK_MONOTONIC, …)`. Linked uniformly into every C11
// fixture binary so safety-net timeouts (test403a/b/c, test404, test405,
// test580) and success-path timeouts (test579) share one clock contract.
//
// The milliseconds are counted by the body of the seam
// `sce:std/clock/monotonic_clock` (../seams/monotonic_clock.c), whose proof
// holds that each reading takes one sample and answers it in milliseconds
// (docs/adr/0170, the amendment of order step 4). This unit is the seam's
// world on a POSIX host: the sample is `clock_gettime(CLOCK_MONOTONIC)`'s,
// whose nanoseconds POSIX keeps below a second, and its seconds are held in 32
// bits, which a monotonic clock counted from boot outgrows after 136 years.
//
// MCU profiles override by linking against a SysTick-backed translation
// unit instead of this one — the contract is "monotonic milliseconds
// from any epoch" and the cpp `std::chrono::steady_clock` shape it
// mirrors makes no stricter assumption.

#define _POSIX_C_SOURCE 199309L

#include <stdint.h>
#include <time.h>

#include "monotonic_clock_body.h"

// The world below the seam: the sample `clock_gettime` took last.
struct monotonic_clock_world {
    struct timespec sample;
};

void monotonic_clock_world_sample(monotonic_clock_world_t *world) {
    clock_gettime(CLOCK_MONOTONIC, &world->sample);
}

uint32_t monotonic_clock_world_read_seconds(monotonic_clock_world_t *world) {
    return (uint32_t)world->sample.tv_sec;
}

uint32_t monotonic_clock_world_read_nanoseconds(monotonic_clock_world_t *world) {
    return (uint32_t)world->sample.tv_nsec;
}

uint64_t _sce_clock_now_ms(void) {
    monotonic_clock_t body = {0};
    monotonic_clock_world_t world = {{0, 0}};
    return monotonic_clock_now_ms(&body, &world);
}
