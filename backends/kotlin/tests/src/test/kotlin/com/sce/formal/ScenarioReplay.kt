// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The replay of a scenario by the Kotlin lane (docs/adr/0115, D15 and the
// converse of D8): what the tests of the turnstile's scenarios and of the
// placard's read a scenario with, give a machine its inputs with, and hold the
// run to the recorded one with.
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
// An input that names a child came to that child from outside the machine's tree
// (docs/adr/0261, D5), and reaches it through the router the machine's host
// gave it.

package com.sce.formal

import com.sce.runtime.Event
import com.sce.runtime.EventMetadata
import com.sce.runtime.RunTrace
import com.sce.runtime.State
import com.sce.runtime.StateMachineEngine
import com.sce.scenarios.ChildRouters
import com.sce.scenarios.RecordedSends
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

/** What a scenario's file is named by after its name (`sce_build::formal::replay::SCENARIO_SUFFIX`). */
private const val SCENARIO_SUFFIX = ".scenario.json"

/** The members of an input of the run trace form, each once. */
private val INPUT_MEMBERS = setOf("kind", "after", "event", "data")

/** The member an input that came to a child has beside them. */
private const val CHILD_MEMBER = "invoke"

/**
 * How many rounds a machine is given after an event, before its run is read: a
 * child session takes what its parent sent it in one round and what it answers
 * may reach the parent in the next. Five is what the scenario replays of every
 * backend give a machine, and a round that finds nothing to do takes no step.
 */
private const val SETTLE_ROUNDS = 5

/** Where an event the environment put on the external queue came from. */
internal enum class InputKind {
    /** It came from outside. */
    ARRIVE,

    /** A delayed send the machine made came due. */
    DUE,
}

/**
 * One event the environment put on the external queue during a scenario,
 * [after] the count of steps of the run that were over when it came, from 1,
 * and [data] the JSON its event carries (docs/adr/0156, D17), one value in
 * the saved form, or `null` for an event that carries none. [child] is the path
 * of the child session it came to, the ids of the invokes that started it joined
 * by `/`, or `null` for an input that came to the machine.
 */
internal data class Input(
    val kind: InputKind,
    val after: Int,
    val event: String,
    val data: String?,
    val child: String? = null,
)

/**
 * A directory of scenarios and of each lane's run of them: the turnstile's
 * `scenarios`, a property's, and `paths`, its suite of paths, and the placard's
 * `child_scenarios`.
 */
internal fun fixtureDir(name: String) = File("sce-build/tests/fixtures/formal_properties", name)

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
internal fun inputsOf(name: String, text: String): List<Input> {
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
        if (input == null || input.keys - CHILD_MEMBER != INPUT_MEMBERS ||
            kind == null || after == null || event == null || data == null
        ) {
            throw AssertionError(
                "$name: inputs[$at] is not an object of a `kind`, an `after`, an `event` and a `data`, " +
                    "and an `invoke` where it came to a child"
            )
        }
        val read = when (kind) {
            "arrive" -> InputKind.ARRIVE
            "due" -> InputKind.DUE
            else -> throw AssertionError("$name: inputs[$at] is of the kind '$kind', which the form does not have")
        }
        val child = input[CHILD_MEMBER]?.let { named ->
            val path = (named as? JsonPrimitive)?.takeIf { it.isString }?.content
            if (read != InputKind.ARRIVE || path == null || path.split('/').any(String::isEmpty)) {
                throw AssertionError(
                    "$name: inputs[$at] is of the kind '$kind' and names the child $named, and an event from " +
                        "outside names one by the ids of its invokes"
                )
            }
            path
        }
        // A number keeps the spelling it was written in, so the data are
        // delivered as the scenario writes them.
        Input(read, after, event, if (data is JsonNull) null else data.toString(), child)
    }
}

/**
 * The run the trace port of [machine] is told when it is given [inputs], each one
 * that names a child by way of the child's router. What a child sends its peers
 * reaches nobody, as the model's sends to a peer leave it.
 */
internal fun <S : State, E : Event> replayOn(
    machine: StateMachineEngine<S, E>,
    name: String,
    inputs: List<Input>,
): RunTrace {
    val trace = RunTrace()
    val children = ChildRouters(RecordedSends())
    machine.registerChildMeshRouters(children.factory)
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
                    val data = input.data ?: ""
                    if (input.child == null) {
                        machine.sendEventByName(input.event, EventMetadata.external(data = data))
                    } else {
                        assertTrue(
                            children.deliver(input.child, input.event, data),
                            "$name: no child of `${input.child}` is running to be sent `${input.event}`"
                        )
                    }
                    repeat(SETTLE_ROUNDS) { machine.tick() }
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
 * Replay each scenario in [scenarios] by [replay] and hold its run to the
 * recorded one; [writer] names how the scenarios are written.
 */
internal fun eachScenarioIsItsRun(
    scenarios: File,
    writer: String,
    replay: (name: String, inputs: List<Input>) -> RunTrace,
) {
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
