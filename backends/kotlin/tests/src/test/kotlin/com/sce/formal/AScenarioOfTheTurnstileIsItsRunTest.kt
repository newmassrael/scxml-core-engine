// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Each scenario of the properties judge's turnstile, replayed by the Kotlin lane
// (docs/adr/0115, D15 and the converse of D8). A scenario is the run TLC gave of
// a violation or a witness, with the events its environment put on the external
// queue; this test gives the machine those events, on a manual clock, with its
// trace port on, and holds the run the port is told to the recorded run
// `<name>.kotlin.json` beside the scenario, byte for byte.
// `sce_build::formal::replay` judges each recorded run to be the scenario's,
// step for step (sce-build/tests/a_scenario_is_the_run_of_every_lane.rs), as it
// judges the Rust and the C11 lanes'. The twin of the Rust lane's
// `a_scenario_of_the_turnstile_is_its_run` and of the C11 lane's
// `c11_a_scenario_of_the_turnstile_is_its_run`.
//
// The harness gives an input once the machine has taken every step it can,
// which is after the step the input names unless the model's environment put it
// on the queue in the middle of a macrostep. A macrostep that also sends to its
// own external queue after that point would take the two in another order here;
// the judge then finds the runs part, which is a defect of this harness to
// settle, and not a verdict about the document. A delayed send comes due by the
// clock moving to the next deadline, which is the earliest: a scenario in which
// the model's time makes a later one due first is one no clock replays, and the
// judge finds that too.
// That move makes every send of the deadline due at once, where the model may
// make them due one at a time with steps between: a `due` input that finds no
// send pending was given by the move before it, and gives nothing. Sends of one
// deadline the model makes due around another event are a run no clock replays
// either.
//
// The machine is the formal fixture's (the kotlin-integration tree's package
// `com.sce.integration.turnstile`); the scenarios are written by
// `sce-codegen formal properties --scenarios
// sce-build/tests/fixtures/formal_properties/scenarios`, and the paths the
// model gives as the turnstile's tests (docs/adr/0156, D16), replayed the same
// way, by `sce-codegen formal paths --suite
// sce-build/tests/fixtures/formal_properties/paths`. Recording the lane's runs
// again, after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 ./gradlew :sce-kotlin-tests:test --tests 'com.sce.formal.*'
//
// Fixture: sce-build/tests/fixtures/formal_properties/turnstile.scxml

package com.sce.formal

import com.sce.integration.turnstile.TurnstileStateMachine
import com.sce.runtime.EventMetadata
import com.sce.runtime.RunTrace
import com.sce.w3c.W3CTestBase
import com.sce.w3c.initializeOnVirtualTime
import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.intOrNull
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.DisplayName
import org.junit.jupiter.api.Test

@DisplayName("Each scenario of the turnstile is its run on the Kotlin lane (docs/adr/0115, D15)")
class AScenarioOfTheTurnstileIsItsRunTest {

    /** Where an event the environment put on the external queue came from. */
    private enum class InputKind {
        /** It came from outside. */
        ARRIVE,

        /** A delayed send the machine made came due. */
        DUE,
    }

    /**
     * One event the environment put on the external queue during a scenario,
     * [after] the count of steps of the run that were over when it came, from 1,
     * and [data] the JSON its event carries (docs/adr/0156, D17), its fields in
     * the saved form, or `null` for an event that carries none.
     */
    private data class Input(val kind: InputKind, val after: Int, val event: String, val data: String?)

    /**
     * A directory of the turnstile's scenarios and of each lane's run of them:
     * `scenarios`, a property's, or `paths`, its suite of paths.
     */
    private fun fixtureDir(name: String) = File("sce-build/tests/fixtures/formal_properties", name)

    /** Each scenario in [scenarios], by its name, in the order of the names. */
    private fun scenarioNames(scenarios: File): List<String> =
        scenarios.listFiles().orEmpty()
            .map { file -> file.name }
            .filter { name -> name.length > SCENARIO_SUFFIX.length && name.endsWith(SCENARIO_SUFFIX) }
            .map { name -> name.removeSuffix(SCENARIO_SUFFIX) }
            .sorted()

    /**
     * The inputs of the scenario [text], which `sce_build::run_trace` reads of
     * reference: every other member of the document is read there and stepped
     * over here. An input with a member the form does not have, or without one
     * it has, is refused rather than replayed in part.
     */
    private fun inputsOf(name: String, text: String): List<Input> {
        val document = Json.parseToJsonElement(text) as? JsonObject
            ?: throw AssertionError("$name: the scenario is no JSON object")
        val listed = document["inputs"] ?: return emptyList()
        val inputs = listed as? JsonArray ?: throw AssertionError("$name: `inputs` is no array")
        return inputs.mapIndexed { at, element ->
            val input = element as? JsonObject
            val kind = (input?.get("kind") as? JsonPrimitive)?.takeIf { it.isString }?.content
            val after = (input?.get("after") as? JsonPrimitive)?.takeIf { !it.isString }?.intOrNull
            val event = (input?.get("event") as? JsonPrimitive)?.takeIf { it.isString }?.content
            val data = input?.get("data")
            if (input == null || input.size != 4 || kind == null || after == null || event == null || data == null) {
                throw AssertionError(
                    "$name: inputs[$at] is not an object of a `kind`, an `after`, an `event` and a `data`"
                )
            }
            val read = when (kind) {
                "arrive" -> InputKind.ARRIVE
                "due" -> InputKind.DUE
                else -> throw AssertionError("$name: inputs[$at] is of the kind '$kind', which the form does not have")
            }
            // A number keeps the spelling it was written in, so the data are
            // delivered as the scenario writes them.
            Input(read, after, event, if (data is JsonNull) null else data.toString())
        }
    }

    /** The run the trace port is told when the turnstile is given [inputs]. */
    private fun replay(name: String, inputs: List<Input>): RunTrace {
        val trace = RunTrace()
        val machine = TurnstileStateMachine(W3CTestBase.createEngine())
        machine.tracePort = { step -> trace.push(step) }
        try {
            // The manual clock goes in before the start: the entry configuration's
            // `<onentry>` may arm a delayed send.
            machine.initializeOnVirtualTime()
            for (input in inputs) {
                val told = trace.steps.size
                assertTrue(
                    told >= input.after,
                    "$name: the machine took $told steps, and the model ${input.after} before `${input.event}` came"
                )
                when (input.kind) {
                    InputKind.ARRIVE -> {
                        // docs/adr/0156, D17: the event carries the data the scenario
                        // gives it, the JSON its delivery reads; one that carries none
                        // is given none.
                        machine.sendEventByName(input.event, EventMetadata.external(data = input.data ?: ""))
                        machine.tick()
                    }
                    InputKind.DUE -> {
                        // None pending: the send came due with an earlier one of its
                        // deadline, and the steps compared say whether it did.
                        machine.timeUntilNextScheduledMs()?.let { wait -> machine.advanceTimeMs(wait) }
                    }
                }
            }
            return trace
        } finally {
            machine.tracePort = null
            machine.cleanup()
        }
    }

    /**
     * Hold [trace] to the recorded run in [file], or record it again when
     * `UPDATE_EXPECT` is set.
     */
    private fun holdsToTheRecordedRun(file: File, trace: RunTrace) {
        val text = trace.toJson()
        if (System.getenv("UPDATE_EXPECT") != null) {
            file.writeBytes(text.encodeToByteArray())
            return
        }
        assertTrue(
            file.isFile,
            "${file.path} cannot be read: record it with `UPDATE_EXPECT=1 ./gradlew " +
                ":sce-kotlin-tests:test --tests 'com.sce.formal.*'`"
        )
        assertEquals(
            file.readBytes().decodeToString(),
            text,
            "the run of ${file.path} is not the recorded one the replay judge reads"
        )
    }

    /**
     * Replay each scenario in [scenarios] and hold its run to the recorded one;
     * [writer] names the command that writes the scenarios.
     */
    private fun eachScenarioIsItsRun(scenarios: File, writer: String) {
        val names = scenarioNames(scenarios)
        assertTrue(
            names.isNotEmpty(),
            "${scenarios.path} holds no scenario: write them with `$writer`"
        )
        for (name in names) {
            val text = File(scenarios, name + SCENARIO_SUFFIX).readText()
            val trace = replay(name, inputsOf(name, text))
            holdsToTheRecordedRun(File(scenarios, "$name.kotlin.json"), trace)
        }
    }

    @Test
    fun eachScenarioOfTheTurnstileIsItsRunOnTheKotlinLane() {
        eachScenarioIsItsRun(fixtureDir("scenarios"), "sce-codegen formal properties --scenarios")
    }

    /** Each path of the turnstile's suite, the model's own test of it (docs/adr/0156, D16). */
    @Test
    fun eachPathOfTheTurnstileIsItsRunOnTheKotlinLane() {
        eachScenarioIsItsRun(fixtureDir("paths"), "sce-codegen formal paths --suite")
    }

    private companion object {
        /** What a scenario's file is named by after its name (`sce_build::formal::replay::SCENARIO_SUFFIX`). */
        const val SCENARIO_SUFFIX = ".scenario.json"
    }
}
