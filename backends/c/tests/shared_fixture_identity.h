// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The identity the shared saved texts name their root by (docs/adr/0150, D6): the id
// `fixture-root` and the incarnation of 16 bytes 0x00 to 0x0f, written
// `000102030405060708090a0b0c0d0e0f`. A host draws an incarnation with the id it gives; a test
// that holds what a machine saves to the text every backend writes gives this one, as it gives the
// id, through `<machine>_init_with_session_identity`. The C++ half is
// `tests/integration/SharedFixtureIdentity.h`.

#ifndef SCE_C_TESTS_SHARED_FIXTURE_IDENTITY_H
#define SCE_C_TESTS_SHARED_FIXTURE_IDENTITY_H

#include "sce/session_id.h"

#define SCE_FIXTURE_ROOT_ID "fixture-root"
#define SCE_FIXTURE_INCARNATION_TEXT "000102030405060708090a0b0c0d0e0f"

// The incarnation the shared texts hold at their root.
static inline sce_incarnation_t sce_fixture_incarnation(void) {
    sce_incarnation_t incarnation;
    for (size_t at = 0u; at < SCE_INCARNATION_LEN; ++at) {
        incarnation.bytes[at] = (uint8_t)at;
    }
    return incarnation;
}

#endif
