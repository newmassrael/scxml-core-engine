// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The state of the copying body of the seam `sce:std/link/link_tx`
// (link_tx_copying.c), which a C11 link driver that hands its stack a copy of
// each frame makes, and which the harness of the body's proof reads beside it.

#ifndef SCE_RUNTIME_SEAMS_LINK_TX_COPYING_H
#define SCE_RUNTIME_SEAMS_LINK_TX_COPYING_H

#include "generated/link_tx.h"

// The copy of the frame the stack was handed last, of the type named by the
// limit frame_max, so the body compiles unchanged at every number a deployment
// gives it.
struct link_tx {
    link_tx_bytes_frame_max_t staged;
};

#endif  // SCE_RUNTIME_SEAMS_LINK_TX_COPYING_H
