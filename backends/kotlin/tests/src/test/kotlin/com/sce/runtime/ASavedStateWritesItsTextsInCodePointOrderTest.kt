// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a saved state writes in order by a text is ordered by the text's code
// points, the order of its UTF-8 bytes (docs/adr/0151, D2), so the text one
// machine writes is every backend's. `String.compareTo` compares UTF-16 units,
// which put U+10000, a surrogate pair, before U+E000.

package com.sce.runtime

import kotlin.test.Test
import kotlin.test.assertTrue

class ASavedStateWritesItsTextsInCodePointOrderTest {

    @Test
    fun `a host invocation's params are written by the code points of their names`() {
        val state = SavedState(
            shape = "a".repeat(64),
            configuration = listOf("working"),
            current = "working",
            variables = emptyMap(),
            hostInvokes = listOf(
                SavedHostInvoke(
                    processorType = "http",
                    invokeId = "fetch",
                    params = linkedMapOf("\uD800\uDC00" to listOf("past"), "\uE000" to listOf("private")),
                ),
            ),
        )
        val text = state.toJson()
        val privateUse = text.indexOf("\"\uE000\":")
        val past = text.indexOf("\"\uD800\uDC00\":")
        assertTrue(privateUse >= 0 && past >= 0, text)
        assertTrue(privateUse < past, "U+E000 is written before U+10000: $text")
    }
}
