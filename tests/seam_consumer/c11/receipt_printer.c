// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C11 body of the seam ../documents/receipt.scxml: it keeps nothing between
// two calls, and `issue` hands the printer below the seam the code it was given,
// a byte string held in the C forge runtime's representation (`sce/c/forge/bytes.h`,
// which the generated header includes).

#include "receipt_printer.h"

void receipt_issue(receipt_t *self, receipt_world_t *world, const receipt_bytes_code_max_t *code) {
    (void)self;
    receipt_world_print(world, code);
}

bool receipt_invariant(const receipt_t *self) {
    (void)self;
    return true;
}
