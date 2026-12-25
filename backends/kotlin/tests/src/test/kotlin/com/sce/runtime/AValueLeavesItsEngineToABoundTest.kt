// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// How deep a value leaves the script engine that holds it (docs/adr/0246, D2).
//
// A script nests a value with no text at all: `a = [a]` in a loop, or
// `a.self = a`, which has no end. A `<param>`, a `<content expr>` or a name of a
// `namelist` copies it out by recursion, and past the thread's stack that was a
// `StackOverflowError` in the middle of a macrostep, or the text `null` where the
// engine itself refused to write it. It is one bound now, that of a JSON text, and
// one failure, which generated code answers with `error.execution`.
//
// What generated code calls is protected, so it is asked through [SendProbe].

package com.sce.runtime

import com.sce.scripting.RhinoScriptEngine
import com.sce.scripting.lua.LuaScriptEngine
import com.sce.scripting.quickjs.QuickJSScriptEngine
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class AValueLeavesItsEngineToABoundTest {

    @Test
    fun `a value leaves QuickJS to the bound`() = leavesToTheBound(QuickJSScriptEngine())

    @Test
    fun `a value leaves Rhino to the bound`() = leavesToTheBound(RhinoScriptEngine())

    @Test
    fun `a value leaves Lua to the bound`() = leavesToTheBound(LuaScriptEngine())

    /**
     * The Lua engine copies a value out where it is evaluated, through a stack of
     * its own that Lua sizes for twenty values. Red where a refusal leaves the
     * containers it stood in on that stack, which the last of these evaluations
     * would then find full, and where a value is pushed past what was asked for.
     */
    @Test
    fun `a refusal leaves nothing on the stack of a Lua session`() {
        val engine = LuaScriptEngine()
        val sid = "lua_stack"
        engine.createSession(sid)
        try {
            engine.executeScript(sid, "var ring = {}; ring.self = ring;")
            repeat(20_000) {
                assertFailsWith<ScriptEngineException> { engine.evaluateExpr(sid, "ring") }
            }
            assertEquals(
                VALUE_NESTS_TOO_DEEP,
                assertFailsWith<ScriptEngineException> { engine.getVariable(sid, "ring") }.message,
            )
            engine.setVariable(sid, "handed", nested(Json.MAX_DEPTH))
            assertEquals(Json.MAX_DEPTH, depthOf(engine.evaluateExpr(sid, "handed")))
        } finally {
            engine.destroySession(sid)
        }
    }

    /**
     * An item of a `<foreach>` stays in the Lua session, so an element of any
     * depth is one, and it is the array's own object. Red where the engine copies
     * it out and back, which refuses the first and answers another object.
     */
    @Test
    fun `an item of a foreach on Lua never leaves its session`() {
        val engine = LuaScriptEngine()
        val sid = "lua_items"
        engine.createSession(sid)
        try {
            engine.executeScript(sid, "var ring = {}; ring.self = ring; var items = [ring, ring];")
            var same = 0
            engine.executeForeach(sid, "items", "item", "index") {
                if (engine.evaluateCondition(sid, "item === ring && item.self === items[index]")) same++
            }
            assertEquals(2, same, "each item is the object its array holds")
        } finally {
            engine.destroySession(sid)
        }
    }

    /** Values a script nests to the bound and past it, by arrays and by objects, and one that holds itself. */
    private fun leavesToTheBound(engine: ScxmlScriptEngine) {
        val probe = SendProbe()
        val sid = "leaves_to_the_bound"
        engine.createSession(sid)
        try {
            engine.executeScript(
                sid,
                "var atTheBound = []; var pastIt = [[]]; var objects = {}; var pastObjects = {a: {}};" +
                    "for (var i = 1; i < 64; i++) {" +
                    "  atTheBound = [atTheBound]; pastIt = [pastIt];" +
                    "  objects = {a: objects}; pastObjects = {a: pastObjects};" +
                    "}" +
                    "var ring = {}; ring.self = ring;",
            )
            for (deepest in listOf("atTheBound", "objects")) {
                val value = engine.evaluateExpr(sid, deepest)
                assertEquals(Json.MAX_DEPTH, depthOf(probe.carried(value)), deepest)
                assertEquals(Json.MAX_DEPTH, depthOf(Json.parse(probe.valueJson(value))), deepest)
                assertEquals(Json.MAX_DEPTH, depthOf(probe.carried(engine.getVariable(sid, deepest))), deepest)
            }
            for (kept in listOf("pastIt", "pastObjects", "ring")) {
                // An engine refuses it where it is evaluated, or hands out a
                // handle whose copy is refused.
                assertFailsWith<ScriptEngineException>("$kept was copied out") {
                    probe.carried(engine.evaluateExpr(sid, kept))
                }
                assertFailsWith<ScriptEngineException>("$kept was written") {
                    probe.valueJson(engine.evaluateExpr(sid, kept))
                }
                assertFailsWith<ScriptEngineException>("$kept was written to a form") {
                    probe.valueWire(engine.evaluateExpr(sid, kept))
                }
            }
            assertEquals(true, engine.evaluateCondition(sid, "ring.self === ring"), "the session keeps what stays in it")
        } finally {
            engine.destroySession(sid)
        }
    }

    /** What the runtime says of a value past the bound, whichever engine kept it. */
    @Test
    fun `the refusal says what a value may be`() {
        val probe = SendProbe()
        val pastIt = object : EngineHeldValue {
            override fun toJson(): String = "[".repeat(65) + "]".repeat(65)
        }
        assertEquals(VALUE_NESTS_TOO_DEEP, assertFailsWith<ScriptEngineException> { probe.carried(pastIt) }.message)
        assertEquals(VALUE_NESTS_TOO_DEEP, assertFailsWith<ScriptEngineException> { probe.valueJson(pastIt) }.message)
        assertEquals(
            VALUE_NESTS_TOO_DEEP,
            assertFailsWith<ScriptEngineException> { probe.carriedJson(pastIt.toJson()) }.message,
        )
        assertEquals("[[1]]", probe.carriedJson("[[1]]"))
        // One the runtime holds in containers of its own is judged where it stands.
        val inside = listOf(object : EngineHeldValue {
            override fun toJson(): String = "[".repeat(64) + "]".repeat(64)
        })
        assertEquals(VALUE_NESTS_TOO_DEEP, assertFailsWith<ScriptEngineException> { probe.carried(inside) }.message)
        assertTrue("64" in VALUE_NESTS_TOO_DEEP)
    }

    /**
     * An engine that would not write a value did not write `null`: the author's
     * own `toJSON` threw, and what he meant to send is not known. Red where the
     * bridge answers the text `null` for a failed `JSON.stringify`.
     */
    @Test
    fun `a value QuickJS will not write is no null`() {
        val engine = QuickJSScriptEngine()
        val probe = SendProbe()
        engine.createSession("unwritten")
        try {
            val value = engine.evaluateExpr("unwritten", "({toJSON: function () { throw new Error('not this one'); }})")
            val refused = assertFailsWith<ScriptEngineException> { probe.carried(value) }
            assertTrue("not this one" in refused.message.orEmpty(), "it says what the engine said: ${refused.message}")
            assertEquals(null, probe.carried(engine.evaluateExpr("unwritten", "({toJSON: function () {}})")))
        } finally {
            engine.destroySession("unwritten")
        }
    }

    /**
     * The object that names the params, and the list a repeated name makes, are
     * the send's and none of a value's containers: two values at the bound go out
     * under one name, and how deep the whole is, is judged by who reads it.
     */
    @Test
    fun `what names a value is none of its containers`() {
        val deepest = nested(Json.MAX_DEPTH)
        val text = "[".repeat(Json.MAX_DEPTH) + "]".repeat(Json.MAX_DEPTH)
        assertEquals(
            """{"one":$text,"two":[$text,$text]}""",
            SendProbe().eventData(listOf("two" to deepest, "two" to deepest, "one" to deepest)),
        )
    }

    /** [levels] lists, one inside another. */
    private fun nested(levels: Int): Any = (1 until levels).fold(emptyList<Any>()) { held, _ -> listOf(held) }

    private fun depthOf(value: Any?): Int = when (value) {
        is List<*> -> 1 + (value.maxOfOrNull { depthOf(it) } ?: 0)
        is Map<*, *> -> 1 + (value.values.maxOfOrNull { depthOf(it) } ?: 0)
        else -> 0
    }
}
