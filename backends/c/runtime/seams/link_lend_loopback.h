// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The state of the loopback lending body of the seam `sce:std/link/link_lend`
// (link_lend_loopback.c), which the pump of a C11 batching link runs
// (sce/c/forge/link_batch.h), and which the harness of the body's proof reads
// beside it.

#ifndef SCE_RUNTIME_SEAMS_LINK_LEND_LOOPBACK_H
#define SCE_RUNTIME_SEAMS_LINK_LEND_LOOPBACK_H

#include "generated/link_lend.h"

// How many ranges the body holds at once: the ring of the seam's abstract
// state.
#define LINK_LEND_RING 4u

// The ring of the ranges the world still reads, oldest first: `busy` of them
// from `first`, each by its slot and generation.
struct link_lend {
    uint32_t busy;
    uint32_t first;
    link_lend_uint32_array_4_t slots;
    link_lend_uint64_array_4_t generations;
};

#endif  // SCE_RUNTIME_SEAMS_LINK_LEND_LOOPBACK_H
