// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A procedure whose document names an input `pendingEventData` of text has the setter a host
// calls, `setPendingEventData(String)`, beside the property the base holds an event's data in
// (docs/adr/0213, step 6d). The machine below is written the way a generated one is. Were the
// base's setter protected, it would be the same JVM method and this file would not compile
// (an accidental override).

package com.sce.forge.runtime.procedure

import kotlin.test.Test
import kotlin.test.assertEquals

private enum class EchoState { ASK, DONE }

private enum class EchoEvent { NONE, OK }

private class Echo : ProcedureStateMachine<EchoState, EchoEvent>() {
    private var vPendingEventData: String = ""

    fun setPendingEventData(value: String) {
        vPendingEventData = value
    }

    override val noneEvent = EchoEvent.NONE

    override fun initialState() = EchoState.ASK

    override fun isFinal(state: EchoState) = state == EchoState.DONE

    override fun finalStateName(state: EchoState) = if (state == EchoState.DONE) "done" else ""

    override fun executeEntryActions(state: EchoState): Pair<EchoEvent, String> {
        if (state == EchoState.ASK) {
            val handler = serviceHandler ?: return Pair(EchoEvent.NONE, "")
            val response = handler(ProcedureServiceRequest("Echo", addr = vPendingEventData))
            return Pair(if (response.success) EchoEvent.OK else EchoEvent.NONE, response.data)
        }
        doneData["input"] = vPendingEventData
        doneData["event"] = pendingEventData
        return Pair(EchoEvent.NONE, "")
    }

    override fun processTransition(state: EchoState, event: EchoEvent): Triple<EchoState, Int, Boolean>? =
        if (state == EchoState.ASK && event == EchoEvent.OK) Triple(EchoState.DONE, 0, false) else null

    override fun executeTransitionActions(source: EchoState, trIndex: Int): EchoEvent? = null
}

class ProcedureStateMachineTest {
    /** The input's setter sets the input, and the loop alone sets the event's data. */
    @Test
    fun anInputNamedForTheEventDataHasASetterOfItsOwn() {
        val procedure = Echo()
        procedure.setPendingEventData("ecu 7")
        procedure.setServiceHandler { request ->
            ProcedureServiceResponse(success = true, data = "reply to ${request.addr}")
        }
        val result = procedure.runToCompletion()
        assertEquals(
            ProcedureRunResult(
                completed = true,
                finalState = "done",
                doneData = mapOf("input" to "ecu 7", "event" to "reply to ecu 7"),
            ),
            result,
        )
    }
}
