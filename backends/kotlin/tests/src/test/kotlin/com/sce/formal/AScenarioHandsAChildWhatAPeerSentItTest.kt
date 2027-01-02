// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An input of a scenario that names a child (docs/adr/0261, D5), replayed by the
// Kotlin lane on the placard of the properties judge's fixtures, whose child is
// the standard record list: the event reaches the child through the router the
// machine's host gave it, and the child tells its parent, as the model the judge
// composes has it. The twin of the Rust lane's test of the same name.
//
// The machine is the kotlin-static-datamodel tree's package
// `com.sce.integration.static_datamodel.placard`.
//
// Fixture: sce-build/tests/fixtures/formal_properties/placard.scxml

package com.sce.formal

import com.sce.integration.static_datamodel.placard.PlacardStateMachine
import com.sce.runtime.RunTrace
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.DisplayName
import org.junit.jupiter.api.Test

@DisplayName("A scenario hands a child what a peer sent it on the Kotlin lane (docs/adr/0261, D5)")
class AScenarioHandsAChildWhatAPeerSentItTest {

    /** The run of the placard given [inputs]. */
    private fun replay(name: String, inputs: List<Input>): RunTrace = replayOn(PlacardStateMachine(), name, inputs)

    /**
     * Turns red if the lane's child tells its parent another event or other data
     * than the model's copy does, or the input is handed to the machine.
     */
    @Test
    fun eachScenarioOfThePlacardsChildIsItsRunOnTheKotlinLane() {
        eachScenarioIsItsRun(fixtureDir("child_scenarios"), "the placard's two documents and by hand", ::replay)
    }

    /** A scenario whose input names a child the machine does not run is not replayed in part. */
    @Test
    fun anEventForAChildThatDoesNotRunIsRefusedOnTheKotlinLane() {
        val refused = assertThrows(AssertionError::class.java) {
            replay("lists", listOf(Input(InputKind.ARRIVE, 1, "record_list.close", null, "lists")))
        }
        assertTrue(refused.message.orEmpty().contains("no child of `lists` is running"), "${refused.message}")
    }

    /** An input's `invoke` names a child of an event from outside, each id of its path written. */
    @Test
    fun anInvokeThatNamesNoChildIsRefusedOnTheKotlinLane() {
        fun scenario(kind: String, invoke: String) =
            """{"inputs": [{"kind": "$kind", "invoke": $invoke, "after": 1, "event": "go", "data": null}]}"""
        for ((kind, invoke) in listOf(
            "arrive" to "null",
            "arrive" to "\"\"",
            "arrive" to "\"peer//inner\"",
            "arrive" to "1",
            "due" to "\"list\"",
        )) {
            val refused = assertThrows(AssertionError::class.java) { inputsOf("a name", scenario(kind, invoke)) }
            assertTrue(refused.message.orEmpty().contains("names the child"), "${refused.message}")
        }
        assertEquals(
            listOf(Input(InputKind.ARRIVE, 1, "go", null, "peer/inner")),
            inputsOf("a name", scenario("arrive", "\"peer/inner\"")),
        )
    }
}
