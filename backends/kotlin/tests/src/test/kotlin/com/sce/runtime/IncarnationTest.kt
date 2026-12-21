// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.runtime

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertNull

/**
 * docs/adr/0150, D6: the incarnation of a root session, 16 bytes drawn from the
 * platform's randomness, written in its one spelling. Kotlin half of the Rust
 * runtime's `helpers::session_id` tests.
 */
class IncarnationTest {
    @Test
    fun twoDrawnIncarnationsDiffer() {
        assertNotEquals(Incarnation.drawn(), Incarnation.drawn())
    }

    @Test
    fun anIncarnationIsReadBackFromItsOneSpelling() {
        val incarnation = Incarnation.of(ByteArray(Incarnation.SIZE) { (it * 17).toByte() })
        assertEquals("00112233445566778899aabbccddeeff", incarnation.text)
        assertEquals(incarnation, Incarnation.ofText(incarnation.text))
        for (other in listOf("00112233445566778899AABBCCDDEEFF", "00112233445566778899aabbccddee", "", "zz" + "0".repeat(30))) {
            assertNull(Incarnation.ofText(other), other)
        }
        assertFailsWith<IllegalArgumentException> { Incarnation.of(ByteArray(15)) }
    }
}
