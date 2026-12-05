// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The Kotlin lane's runs of the scenarios of the sce-static fixtures that
// `docs/formal` has a model of (`StaticOverflow`, `StaticWrappingCounter`,
// `StaticHostCall`, docs/adr/0156, D17), each step's data with them, recorded
// as the trace `sce-codegen formal traces` judges a behaviour of the
// document's model. The twin of the Rust lane's
// `a_run_of_the_*_scenario_is_the_recorded_run_of_its_model`
// (backends/rust/tests/tests/a_run_is_a_behaviour_of_its_model.rs).
//
// Each test replays one scenario through `com.sce.scenarios.replay`, driven as
// `com.sce.integration.StaticScenarioTest` drives the same machine, so every
// value the scenario expects is held, with the machine's trace port set, and
// holds what the port was told to the recorded run `docs/formal/traces.json`
// declares of that model, byte for byte.
//
// Recording again, after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 ./gradlew :sce-kotlin-tests:test --tests 'com.sce.formal.*'
// then `sce-codegen formal traces --manifest docs/formal/traces.json`, and read
// the diff of the recorded runs.

package com.sce.formal

import com.sce.integration.static_datamodel.static_host_call.RecordingStaticHostCallActions
import com.sce.integration.static_datamodel.static_host_call.StaticHostCallStateMachine
import com.sce.integration.static_datamodel.static_overflow.StaticOverflowStateMachine
import com.sce.integration.static_datamodel.static_wrapping_counter.StaticWrappingCounterStateMachine
import com.sce.integration.staticHostCallCalls
import com.sce.runtime.EventMetadata
import com.sce.runtime.RunTrace
import com.sce.scenarios.parseScenario
import com.sce.scenarios.replay
import java.io.File
import kotlinx.serialization.json.JsonObject
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.DisplayName
import org.junit.jupiter.api.Test

@DisplayName("A run of a sce-static scenario is a behaviour of its model on the Kotlin lane (docs/adr/0156, D17)")
class ARunOfAScenarioIsABehaviourOfItsModelTest {

    /** The scenario of [machine] among the sce-static fixtures. */
    private fun scenario(machine: String): JsonObject =
        parseScenario(File("sce-build/tests/fixtures/static_datamodel/scenarios/$machine.json").readText())

    /** The recorded run of [model]'s document by this lane, as the traces manifest names it. */
    private fun recorded(model: String): File = File("docs/formal/traces/$model.kotlin.json")

    /**
     * Hold [trace] to the recorded run of [model], or record it again when
     * `UPDATE_EXPECT` is set.
     */
    private fun holdsToTheRecordedRun(model: String, trace: RunTrace) {
        val text = trace.toJson()
        val file = recorded(model)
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
            "the run of $model is not the recorded one that `sce-codegen formal traces` judges"
        )
    }

    /**
     * The scenario of `static_overflow`, whose second `up` fails and is refused,
     * is the recorded run of its model, each step's variables with it.
     */
    @Test
    fun aRunOfTheOverflowScenarioIsTheRecordedRunOfItsModel() {
        val trace = RunTrace()
        val sm = StaticOverflowStateMachine()
        sm.tracePort = trace::push
        sm.initialize()
        try {
            replay(
                scenario("static_overflow"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
        holdsToTheRecordedRun("StaticOverflow", trace)
    }

    /**
     * The scenario of `static_wrapping_counter`, which wraps, saturates and ends,
     * is the recorded run of its model.
     */
    @Test
    fun aRunOfTheWrappingScenarioIsTheRecordedRunOfItsModel() {
        val trace = RunTrace()
        val sm = StaticWrappingCounterStateMachine()
        sm.tracePort = trace::push
        sm.initialize()
        try {
            replay(
                scenario("static_wrapping_counter"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
        holdsToTheRecordedRun("StaticWrappingCounter", trace)
    }

    /**
     * The scenario of `static_host_call`, each call of its host told with its
     * arguments, is the recorded run of its model; the host is still handed each
     * call, which the scenario's `host_calls` are read from.
     */
    @Test
    fun aRunOfTheHostCallScenarioIsTheRecordedRunOfItsModel() {
        val trace = RunTrace()
        val host = RecordingStaticHostCallActions()
        val sm = StaticHostCallStateMachine(host)
        sm.tracePort = trace::push
        sm.initialize()
        try {
            replay(
                scenario("static_host_call"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                hostCalls = staticHostCallCalls(host),
            )
        } finally {
            sm.cleanup()
        }
        holdsToTheRecordedRun("StaticHostCall", trace)
    }
}
