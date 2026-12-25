// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// How deep an author's own `JSON.parse` reads (docs/adr/0246, D1), and that a
// script which would spend its thread's stack is one that failed (D3).
//
// Every reader of JSON of every runtime stops at 64 containers. An engine that
// runs the author's ECMAScript brings a `JSON.parse` of its own, which stopped at
// none: a text of nothing but brackets, which a document hands it with one
// `<script>`, ended the JVM. The expectations are the shared table's
// (tests/ecmascript/json_text_depth.json), which the C++ engine reads too.

package com.sce.ecmascript

import com.sce.runtime.ScriptEngineException
import com.sce.runtime.ScxmlScriptEngine
import com.sce.scripting.quickjs.QuickJSScriptEngine
import java.io.File
import java.util.concurrent.atomic.AtomicReference
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private const val DEPTH_TABLE_PATH = "tests/ecmascript/json_text_depth.json"

/** A floor, for the reason [SHARED_TABLE_FLOOR] gives. */
private const val DEPTH_TABLE_FLOOR = 22

/** What a row answers when its evaluation fails, which no value of a script is. */
private object Fails

class AScriptReadsJsonToTheBoundTest {

    @Test
    fun quickJsReadsJsonToTheBound() = measure("QuickJS", QuickJSScriptEngine())

    /**
     * QuickJS counts the stack a call spends and refuses the call past an
     * allowance, which was 1 MiB of a thread that has 1 MiB in all, or less. The
     * allowance is now what the thread has left, so the script is told and may
     * catch it. Red by the end of the JVM if the bridge allows itself more.
     */
    @Test
    fun aRecursionPastTheStackOfItsThreadIsRefusedByQuickJs() {
        val engine = QuickJSScriptEngine()
        engine.createSession("recursion")
        try {
            for (stack in listOf(512L * 1024, 4L * 1024 * 1024)) {
                assertEquals(
                    "RangeError",
                    onAStackOf(stack) {
                        engine.evaluateExpr(
                            "recursion",
                            "(function () { try { return (function deeper() { return 1 + deeper(); })(); } " +
                                "catch (e) { return e.name; } })()",
                        )
                    },
                    "a thread of $stack bytes",
                )
            }
            assertEquals(42L, engine.evaluateExpr("recursion", "40 + 2"), "the session goes on")
        } finally {
            engine.destroySession("recursion")
        }
    }

    /** What [body] answers on a thread given [bytes] of stack, or what it throws. */
    private fun onAStackOf(bytes: Long, body: () -> Any?): Any? {
        val answered = AtomicReference<Result<Any?>>()
        Thread(null, { answered.set(runCatching(body)) }, "a stack of $bytes", bytes).also { it.start() }.join()
        return answered.get().getOrThrow()
    }

    private fun measure(engineName: String, engine: ScxmlScriptEngine) {
        val table = Json.parseToJsonElement(File(DEPTH_TABLE_PATH).readText()).jsonObject
        val cases = table.getValue("cases").jsonArray.map { it.jsonObject }
        assertTrue(cases.size >= DEPTH_TABLE_FLOOR, "the table lost cases: ${cases.size}")
        val failures = mutableListOf<String>()
        cases.forEachIndexed { index, row ->
            val why = row.getValue("why").jsonPrimitive.content
            val expected = answerOf(row.getValue("expect").jsonObject)
            val sessionId = "json_text_depth_$index"
            engine.createSession(sessionId)
            try {
                val setup = row.getValue("setup").jsonPrimitive.content
                if (setup.isNotEmpty()) engine.executeScript(sessionId, setup)
                val answered = try {
                    engine.evaluateExpr(sessionId, row.getValue("source").jsonPrimitive.content)
                } catch (_: ScriptEngineException) {
                    Fails
                }
                // An engine may hold a whole number as an integer or as a double.
                val read = if (answered is Number) answered.toDouble() else answered
                if (read != expected) failures += "$why: answered $read, not $expected"
            } finally {
                engine.destroySession(sessionId)
            }
        }
        assertTrue(failures.isEmpty(), "$engineName:\n" + failures.joinToString("\n"))
    }

    private fun answerOf(expect: JsonObject): Any = when {
        "number" in expect -> expect.getValue("number").jsonPrimitive.double
        "string" in expect -> expect.getValue("string").jsonPrimitive.content
        "bool" in expect -> expect.getValue("bool").jsonPrimitive.boolean
        "fails" in expect -> Fails
        // Read as "no answer", a typo in a key would retire its case silently.
        else -> error("a case has no readable expectation: $expect")
    }
}
