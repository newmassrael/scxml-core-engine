// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.forge.runtime

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Two texts are ordered by their code points, a prefix first (docs/adr/0151,
 * D2), which is the order of their UTF-8 bytes and not the order of their
 * UTF-16 units that `String.compareTo` gives.
 */
class TextTest {

    private fun sign(value: Int): Int = if (value < 0) -1 else if (value > 0) 1 else 0

    @Test
    fun aCodePointPastTheBasicPlaneIsAfterOneFromE000ToFFFF() {
        // U+E000 is one unit, U+10000 the pair D800 DC00: the units order the
        // pair first, the code points order it last.
        val privateUse = "\uE000"
        val past = "\uD800\uDC00"
        assertTrue(privateUse.compareTo(past) > 0, "Kotlin's own order is the units'")
        assertEquals(-1, sign(SceText.order(privateUse, past)))
        assertEquals(1, sign(SceText.order(past, privateUse)))
        assertEquals(-1, sign(SceText.order("\uFFFF", "\uD83D\uDE00")))
        assertEquals(1, sign(SceText.order("a\uD83D\uDE00", "a\uFFFD")))
    }

    @Test
    fun aPrefixIsBeforeTheTextItStarts() {
        assertEquals(-1, sign(SceText.order("", "a")))
        assertEquals(-1, sign(SceText.order("ab", "abc")))
        assertEquals(1, sign(SceText.order("abc", "ab")))
        assertEquals(-1, sign(SceText.order("\uD800\uDC00", "\uD800\uDC00\uE000")))
    }

    @Test
    fun aTextIsTheSameAsItself() {
        for (text in listOf("", "a", "\uE000", "\uD800\uDC00", "a\u00E9\u4E2D\uD83D\uDE00")) {
            assertEquals(0, SceText.order(text, text), "${text.length} units")
            assertEquals(0, SceText.order(text, text + ""), "a copy of ${text.length} units")
        }
        // A precomposed letter and its decomposition are two texts: no
        // normalization stands between the code points and the order.
        assertEquals(-1, sign(SceText.order("e\u0301", "\u00E9")))
    }

    @Test
    fun theOrderIsTheOrderOfTheUtf8Bytes() {
        val texts = listOf(
            "", "a", "ab", "\u007F", "\u0080", "\uD7FF", "\uE000", "\uFFFF",
            "\uD800\uDC00", "\uDBFF\uDFFF", "a\uE000", "a\uD800\uDC00",
        )
        for (left in texts) {
            for (right in texts) {
                val l = left.encodeToByteArray()
                val r = right.encodeToByteArray()
                var bytes = 0
                var at = 0
                while (bytes == 0 && at < l.size && at < r.size) {
                    bytes = (l[at].toInt() and 0xFF) - (r[at].toInt() and 0xFF)
                    at += 1
                }
                if (bytes == 0) bytes = l.size - r.size
                assertEquals(
                    sign(bytes),
                    sign(SceText.order(left, right)),
                    "${left.length} and ${right.length} units",
                )
            }
        }
    }
}
