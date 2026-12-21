// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import SceRuntime

/// The incarnation the shared saved-state fixtures give their root, beside its id `fixture-root` (docs/adr/0150,
/// D6): the bytes 0 to 15, written `000102030405060708090a0b0c0d0e0f`. A machine made under both saves the shared
/// text byte for byte.
let fixtureIncarnation: Incarnation = {
    guard let incarnation = Incarnation(bytes: (0..<UInt8(Incarnation.size)).map { $0 }) else {
        preconditionFailure("16 bytes are an incarnation")
    }
    return incarnation
}()
