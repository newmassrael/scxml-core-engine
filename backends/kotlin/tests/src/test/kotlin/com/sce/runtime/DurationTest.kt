// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A <send> delay is read as one CSS2 time on every engine (ARCHITECTURE.md,
// "Durations (Single Source of Truth)"). The cases live in
// tests/durations/css2_time.json, read here with this runtime's own parser, so
// `SendHelper.parseDelayUs` is measured against the same table as every other
// engine's reader.

package com.sce.runtime

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class DurationTest {
    @Test
    fun `a delay is read as the one CSS2 time every engine reads`() {
        val table = Json.parse(File("tests/durations/css2_time.json").readText()) as Map<*, *>
        val cases = table["cases"] as List<*>
        assertTrue(cases.size >= 20, "the table lost cases: ${cases.size}")
        for (case in cases) {
            val fields = case as Map<*, *>
            val name = fields["name"] as String
            val text = fields["text"] as String
            val want = (fields["us"] as Json.Number?)?.text?.toLong()
            assertEquals(want, SendHelper.parseDelayUs(text), "$name: \"$text\"")
        }
    }

    // A delay below a millisecond is held as its microseconds, and the
    // engine's clock, which ticks in milliseconds, waits the next whole tick
    // for it and never none (ARCHITECTURE.md, "Durations").
    @Test
    fun `a delay below a tick waits a whole tick`() {
        assertEquals(300L, SendHelper.parseDelayUs("0.3ms"))
        assertEquals(1L, SendHelper.delayTicksMs(300L))
        assertEquals(2L, SendHelper.delayTicksMs(1_500L))
        assertEquals(2L, SendHelper.delayTicksMs(2_000L))
        assertEquals(0L, SendHelper.delayTicksMs(0L))
    }
}
