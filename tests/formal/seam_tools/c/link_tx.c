// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The body of the operation `tx` of the fixture's seam (link_tx.h). Built with
// `-D SCE_SEAM_TOOLS_OVERRUN`, its copy runs one byte past the frame, which
// the bounds check refuses (../README.md).

#include "link_tx.h"

#ifdef SCE_SEAM_TOOLS_OVERRUN
#define LINK_TX_COPIED (LINK_TX_MAX_FRAME + 1u)
#else
#define LINK_TX_COPIED LINK_TX_MAX_FRAME
#endif

tx_result_t link_tx_tx(link_tx_t *self, link_tx_world_t *world, const uint8_t frame[LINK_TX_MAX_FRAME]) {
    (void)self;
    uint8_t staged[LINK_TX_MAX_FRAME];
    for (size_t i = 0; i < LINK_TX_COPIED; i++) {
        staged[i] = frame[i];
    }
    return link_tx_world_transmit(world, staged);
}
