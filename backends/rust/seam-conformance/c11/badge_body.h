// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The state of the C11 body of the seam `documents/badge.scxml` (badge.c),
// which the harness of the body's proof reads beside it.

#ifndef SCE_SEAM_CONFORMANCE_BADGE_BODY_H
#define SCE_SEAM_CONFORMANCE_BADGE_BODY_H

#include "generated/badge.h"

// The name of the badge's holder, a text of at most 8 bytes held in the buffer
// of its bound and the byte of its terminator.
struct badge {
    sce_static_string_8_t holder;
};

#endif  // SCE_SEAM_CONFORMANCE_BADGE_BODY_H
