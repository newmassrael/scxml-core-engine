// SCE-GENERATED — DO NOT EDIT
// source-hash: a660a4903c736b545559f2b77072cef9c13f48f22ceb2f01982588783248debd
// source: test234.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/234/test234.scxml#_invoke_1
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test234.scxml:44 :: _machine

package com.sce.generated.test234

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test234SceSynthInvokeInvoke1State : State {
    data object Sub0 : Test234SceSynthInvokeInvoke1State
    data object SubFinal2 : Test234SceSynthInvokeInvoke1State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test234SceSynthInvokeInvoke1Event : Event {
    sealed interface Error : Test234SceSynthInvokeInvoke1Event {
        data object Execution : Error
    }
    data object Timeout : Test234SceSynthInvokeInvoke1Event
}
// --- State Machine (W3C SCXML) ---

class Test234SceSynthInvokeInvoke1StateMachine(
) : StateMachineEngine<Test234SceSynthInvokeInvoke1State, Test234SceSynthInvokeInvoke1Event>() {

    override val initialState: Test234SceSynthInvokeInvoke1State = Test234SceSynthInvokeInvoke1State.Sub0

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = true

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = false

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: Test234SceSynthInvokeInvoke1State): Boolean = when (state) {
        is Test234SceSynthInvokeInvoke1State.SubFinal2 -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test234SceSynthInvokeInvoke1State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test234SceSynthInvokeInvoke1State, HistoryId>> =
            listOf(StateTarget(Test234SceSynthInvokeInvoke1State.Sub0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: sub0's transition 0, as the microstep reads it.
        val transitionSub0At0 = EnabledTransition<Test234SceSynthInvokeInvoke1State, HistoryId>(
            Test234SceSynthInvokeInvoke1State.Sub0,
            listOf(StateTarget(Test234SceSynthInvokeInvoke1State.SubFinal2)),
            0,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test234SceSynthInvokeInvoke1State? = when (stateId) {
        "sub0" -> Test234SceSynthInvokeInvoke1State.Sub0
        "subFinal2" -> Test234SceSynthInvokeInvoke1State.SubFinal2
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test234SceSynthInvokeInvoke1State): String = when (state) {
        is Test234SceSynthInvokeInvoke1State.Sub0 -> "sub0"
        is Test234SceSynthInvokeInvoke1State.SubFinal2 -> "subFinal2"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test234SceSynthInvokeInvoke1State): Int = when (state) {
        is Test234SceSynthInvokeInvoke1State.Sub0 -> 0
        is Test234SceSynthInvokeInvoke1State.SubFinal2 -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test234SceSynthInvokeInvoke1Event? = when (name) {
        "error.execution" -> Test234SceSynthInvokeInvoke1Event.Error.Execution
        "timeout" -> Test234SceSynthInvokeInvoke1Event.Timeout
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test234SceSynthInvokeInvoke1Event): String? = when (event) {
        is Test234SceSynthInvokeInvoke1Event.Error.Execution -> "error.execution"
        is Test234SceSynthInvokeInvoke1Event.Timeout -> "timeout"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test234SceSynthInvokeInvoke1State, event: Test234SceSynthInvokeInvoke1Event?): EnabledTransition<Test234SceSynthInvokeInvoke1State, HistoryId>? = when (state) {
        is Test234SceSynthInvokeInvoke1State.Sub0 -> firstEnabledTransitionOfSub0(state, event)
        else -> null
    }


    // sub0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfSub0(state: Test234SceSynthInvokeInvoke1State, event: Test234SceSynthInvokeInvoke1Event?): EnabledTransition<Test234SceSynthInvokeInvoke1State, HistoryId>? = when {
        event is Test234SceSynthInvokeInvoke1Event.Timeout -> TransitionsPart0.transitionSub0At0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test234.scxml:44 :: _machine
    override fun onEntry(state: Test234SceSynthInvokeInvoke1State, isDefaultEntry: Boolean) {
        when (state) {
            is Test234SceSynthInvokeInvoke1State.Sub0 -> onEntryOfSub0()
            is Test234SceSynthInvokeInvoke1State.SubFinal2 -> onEntryOfSubFinal2()
        }
    }


    private fun onEntryOfSub0() {
                // SCE-MAP: test234.scxml:45 :: sub0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(2000000L), Test234SceSynthInvokeInvoke1Event.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfSubFinal2() {
                // SCE-MAP: test234.scxml:51 :: subFinal2 :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test234.scxml:44 :: _machine
    override fun onExit(state: Test234SceSynthInvokeInvoke1State) {
        when (state) {
            is Test234SceSynthInvokeInvoke1State.Sub0 -> onExitOfSub0()
            is Test234SceSynthInvokeInvoke1State.SubFinal2 -> onExitOfSubFinal2()
        }
    }


    private fun onExitOfSub0() {
                // SCE-MAP: test234.scxml:45 :: sub0 :: _state_body
    }

    private fun onExitOfSubFinal2() {
                // SCE-MAP: test234.scxml:51 :: subFinal2 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test234.scxml:44 :: _machine
    override fun executeTransitionContent(source: Test234SceSynthInvokeInvoke1State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
