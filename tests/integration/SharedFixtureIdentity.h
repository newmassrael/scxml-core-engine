// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The identity the shared saved-state fixtures give their root
// (sce-build/tests/fixtures/static_datamodel/saved/): the id `fixture-root` and the
// incarnation of the bytes 0 to 15, written "000102030405060708090a0b0c0d0e0f"
// (docs/adr/0150, D6). A machine given both writes the shared texts byte for byte, on every
// backend.

#pragma once

#include "common/SessionId.h"

#include <cstddef>
#include <cstdint>

namespace SCE::Tests {

/// The id the shared fixtures name their root by.
inline constexpr const char *kFixtureRootId = "fixture-root";

/// The incarnation the shared format-5 fixtures give their root: the bytes 0 to 15.
inline ::SCE::SessionId::Incarnation fixtureIncarnation() {
    ::SCE::SessionId::Incarnation incarnation{};
    for (std::size_t at = 0; at < incarnation.size(); ++at) {
        incarnation[at] = static_cast<std::uint8_t>(at);
    }
    return incarnation;
}

}  // namespace SCE::Tests
