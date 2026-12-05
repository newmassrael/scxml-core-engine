// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The state of the body of the seam `sce:std/clock/monotonic_clock`
// (monotonic_clock.c), which the POSIX clock (../posix/clock.c) makes to read
// its clock through, and which the harness of the body's proof reads beside it.

#ifndef SCE_RUNTIME_SEAMS_MONOTONIC_CLOCK_BODY_H
#define SCE_RUNTIME_SEAMS_MONOTONIC_CLOCK_BODY_H

#include <stdint.h>

#include "generated/monotonic_clock.h"

// The body keeps nothing between two readings. C11 declares no struct of no
// member, so its one member is a byte no function reads.
struct monotonic_clock {
    uint8_t unread;
};

#endif  // SCE_RUNTIME_SEAMS_MONOTONIC_CLOCK_BODY_H
