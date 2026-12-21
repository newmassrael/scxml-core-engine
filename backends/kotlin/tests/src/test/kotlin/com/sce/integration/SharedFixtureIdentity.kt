// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.integration

import com.sce.runtime.Incarnation

/**
 * The incarnation the shared saved-state fixtures give their root, beside its
 * id `fixture-root` (docs/adr/0150, D6): the bytes 0 to 15, written
 * `000102030405060708090a0b0c0d0e0f`. A machine built under both saves the
 * shared text byte for byte.
 */
internal val FIXTURE_INCARNATION: Incarnation = Incarnation.of(ByteArray(Incarnation.SIZE) { it.toByte() })
