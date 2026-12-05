// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The trace port's writer (docs/adr/0115, D4 and D8) lays a run out in the one
// run trace format every lane writes (tests/forge/conformance/run_trace.schema.json),
// byte for byte as the Rust lane's `trace_port` and the C11 lane's
// `sce/trace_json.h` do: the cases are theirs, with this lane's name. That a run
// tells the port each step it takes is held by the Kotlin lane's recorded runs
// (`com.sce.formal.ARunIsABehaviourOfItsModelTest` in :sce-kotlin-w3c) and by
// `AComputedEventNameIsMatchedLikeAnyOtherTest`; that it says the data of each
// step (docs/adr/0156, D17) by `StaticDatamodelTest.aTracedStaticRunSaysItsData`.

package com.sce.runtime

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class TracePortTest {
    private fun step(kind: TraceStepKind): TraceStep = TraceStep(
        kind = kind,
        event = "go.on",
        fired = listOf(TraceFired("s0", 2)),
        exited = listOf("s01", "s0"),
        entered = listOf("s1"),
        configuration = listOf("s1"),
        outcome = "pass",
        data = """{"n":1}""",
        datamodel = """{"x":1}""",
        called = listOf(TraceCall("beep", """{"n":2}"""), TraceCall("reset")),
    )

    /** `step` with nothing said of its data. */
    private fun bare(kind: TraceStepKind): TraceStep =
        step(kind).copy(data = null, datamodel = null, called = emptyList())

    /** What the steps of [step] say of their data, as the format writes it. */
    private val said =
        """, "datamodel": {"x":1}, "called": [{"name": "beep", "arguments": {"n":2}}, """ +
            """{"name": "reset", "arguments": null}]"""

    /**
     * Each kind writes the fields the format asks of it, in its order, the data of
     * each step among them (docs/adr/0156, D17). Turns red if a field is dropped,
     * moved, or written for a kind that has none.
     */
    @Test
    fun `each kind writes the fields the format asks of it`() {
        assertEquals(
            """{"kind": "start", "entered": ["s1"], "configuration": ["s1"]""" + said + "}",
            step(TraceStepKind.START).toJson(),
        )
        assertEquals(
            """{"kind": "eventless", "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], """ +
                """"entered": ["s1"], "configuration": ["s1"]""" + said + "}",
            step(TraceStepKind.EVENTLESS).toJson(),
        )
        assertEquals(
            """{"kind": "internal", "event": "go.on", "data": {"n":1}, "fired": [{"source": "s0", "index": 2}], """ +
                """"exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]""" + said + "}",
            step(TraceStepKind.INTERNAL).toJson(),
        )
        assertEquals(
            """{"kind": "external", "event": "go.on", "data": {"n":1}, "fired": [{"source": "s0", "index": 2}], """ +
                """"exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]""" + said + "}",
            step(TraceStepKind.EXTERNAL).toJson(),
        )
        assertEquals(
            """{"kind": "stop", "exited": ["s01", "s0"], "outcome": "pass"""" + said + "}",
            step(TraceStepKind.STOP).toJson(),
        )
        assertEquals(
            """{"kind": "stop", "exited": ["s01", "s0"], "outcome": null, "datamodel": null, "called": []}""",
            bare(TraceStepKind.STOP).copy(outcome = null).toJson(),
        )
        assertEquals(
            """{"kind": "external", "event": "go.on", "data": null, "fired": [{"source": "s0", "index": 2}], """ +
                """"exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"], """ +
                """"datamodel": null, "called": []}""",
            bare(TraceStepKind.EXTERNAL).toJson(),
        )
    }

    @Test
    fun `a trace is written with its version and lane one step to a line`() {
        val trace = RunTrace()
        assertEquals("{\n  \"version\": 2,\n  \"lane\": \"kotlin\",\n  \"steps\": []\n}\n", trace.toJson())
        trace.push(bare(TraceStepKind.START))
        trace.push(bare(TraceStepKind.STOP))
        assertEquals(
            "{\n  \"version\": 2,\n  \"lane\": \"kotlin\",\n  \"steps\": [\n    " +
                "{\"kind\": \"start\", \"entered\": [\"s1\"], \"configuration\": [\"s1\"], " +
                "\"datamodel\": null, \"called\": []},\n    " +
                "{\"kind\": \"stop\", \"exited\": [\"s01\", \"s0\"], \"outcome\": \"pass\", " +
                "\"datamodel\": null, \"called\": []}\n  ]\n}\n",
            trace.toJson(),
        )
        assertEquals(2, trace.steps.size)
    }

    @Test
    fun `a name is written as a JSON string`() {
        val quoted = bare(TraceStepKind.START).copy(entered = listOf("a\"b\\c"), configuration = emptyList())
        assertEquals(
            """{"kind": "start", "entered": ["a\"b\\c"], "configuration": [], "datamodel": null, "called": []}""",
            quoted.toJson(),
        )
    }

    /**
     * docs/adr/0156, D17: an event step says the data its delivery carried, the
     * JSON written again as one compact value with each number in the spelling it
     * came in, nothing for a delivery that carried nothing, and a text that is no
     * JSON as the string it is. Turns red if the data are dropped, rewritten into
     * another form, or guessed at.
     */
    @Test
    fun `an event step says the data its delivery carried`() {
        assertEquals(
            """{"amount":200,"who":"ab","total":"18446744073709551615"}""",
            saidData("""{ "amount" : 200, "who": "a\u0062", "total": "18446744073709551615" }"""),
        )
        assertNull(saidData(""))
        assertEquals("\"not json\"", saidData("not json"))
    }
}
