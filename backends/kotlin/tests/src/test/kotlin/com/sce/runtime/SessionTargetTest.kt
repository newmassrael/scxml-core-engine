// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A target that names a session by its id is read by one function in every
// lane (docs/adr/0214, the amendment of 2026-12-09). The cases live in
// tests/send_target/session_target_cases.json, read here with this runtime's
// own parser, so `SendHelper.classifyTarget` is measured against the same
// table as every other engine's classifier.

package com.sce.runtime

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class SessionTargetTest {
    // Red if a location is decoded other than as RFC 3986's octets read as
    // UTF-8, if a location naming no session is taken for some session, or if
    // a written id is decoded.
    @Test
    fun `a session target is read as every lane reads it`() {
        val table = Json.parse(File("tests/send_target/session_target_cases.json").readText()) as Map<*, *>
        val cases = table["cases"] as List<*>
        assertTrue(cases.size >= 20, "the table lost cases: ${cases.size}")
        for (case in cases) {
            val fields = case as Map<*, *>
            val name = fields["name"] as String
            val target = fields["target"] as String
            val own = fields["own"] as String
            val want = when (val kind = fields["kind"] as String) {
                "self" -> SendHelper.SendTarget.SelfExternal
                "session" -> SendHelper.SendTarget.Session(fields["id"] as String)
                "unreachable" -> SendHelper.SendTarget.Unreachable
                else -> error("$name: no kind $kind")
            }
            assertEquals(want, SendHelper.classifyTarget(target, own), "$name: \"$target\" from \"$own\"")
        }
    }
}
