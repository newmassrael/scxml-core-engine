// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The state of the C11 body of the seam ../documents/receipt.scxml
// (receipt_printer.c), which main.c calls through the header sce_add_forge
// generated from the seam.

#ifndef SCE_SEAM_CONSUMER_RECEIPT_PRINTER_H
#define SCE_SEAM_CONSUMER_RECEIPT_PRINTER_H

#include <stdint.h>

#include "receipt.h"

// The body keeps nothing between two calls. C11 declares no struct of no
// member, so its one member is a byte no function reads.
struct receipt {
    uint8_t unread;
};

#endif  // SCE_SEAM_CONSUMER_RECEIPT_PRINTER_H
