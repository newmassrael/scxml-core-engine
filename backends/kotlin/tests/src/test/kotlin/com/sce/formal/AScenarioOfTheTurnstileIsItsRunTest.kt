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
// What gives the machine its inputs and holds its run is `ScenarioReplay.kt`
// beside this file.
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
import com.sce.runtime.RunTrace
import com.sce.w3c.W3CTestBase
import org.junit.jupiter.api.DisplayName
import org.junit.jupiter.api.Test

@DisplayName("Each scenario of the turnstile is its run on the Kotlin lane (docs/adr/0115, D15)")
class AScenarioOfTheTurnstileIsItsRunTest {

    /** The run of the turnstile given [inputs]. */
    private fun replay(name: String, inputs: List<Input>): RunTrace =
        replayOn(TurnstileStateMachine(W3CTestBase.createEngine()), name, inputs)

    @Test
    fun eachScenarioOfTheTurnstileIsItsRunOnTheKotlinLane() {
        eachScenarioIsItsRun(fixtureDir("scenarios"), "sce-codegen formal properties --scenarios", ::replay)
    }

    /** Each path of the turnstile's suite, the model's own test of it (docs/adr/0156, D16). */
    @Test
    fun eachPathOfTheTurnstileIsItsRunOnTheKotlinLane() {
        eachScenarioIsItsRun(fixtureDir("paths"), "sce-codegen formal paths --suite", ::replay)
    }
}
