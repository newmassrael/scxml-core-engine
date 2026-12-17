// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A regular expression read back from a saved state (docs/adr/0149, D3): held to
// its bytes and then to RFC 9485's grammar and its bound of states, so a restore
// refuses a value a machine never holds as a StateRefusal.

package com.sce.runtime

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class SavedRegexpTest {

    @Test
    fun `a regular expression within its bounds is read back as the text it is`() {
        assertEquals("a+(b|c)", SavedValues.regexp("a+(b|c)", "r", 8, 1024))
    }

    @Test
    fun `a text that is no regular expression is refused where its grammar stops`() {
        val invalid = assertFailsWith<StateRefusal> { SavedValues.regexp("(a", "r", 8, 1024) }
        assertEquals("'r' is no I-Regexp (RFC 9485): its grammar stops at byte 2", invalid.message)
    }

    @Test
    fun `a regular expression past its states or its bytes is refused`() {
        val states = assertFailsWith<StateRefusal> { SavedValues.regexp("abcd", "r", 8, 4) }
        assertEquals("'r' is a regular expression of 5 states, past the 4 its type holds", states.message)
        val bytes = assertFailsWith<StateRefusal> { SavedValues.regexp("abcdefghi", "r", 8, 1024) }
        assertEquals("'r' holds 9 UTF-8 bytes, past the 8 it is bounded by", bytes.message)
    }
}
