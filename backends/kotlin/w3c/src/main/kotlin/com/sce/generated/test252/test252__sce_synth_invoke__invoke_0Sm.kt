// SCE-GENERATED — DO NOT EDIT
// source-hash: 8720b69ca6f55cb7506578dbeddd626d2d1217d963ce3c9ae4deb7f97e0e49df
// source: test252.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/252/test252.scxml#_invoke_0
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test252.scxml:26 :: _machine

package com.sce.generated.test252

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test252SceSynthInvokeInvoke0State : State {
    data object Sub0 : Test252SceSynthInvokeInvoke0State
    data object SubFinal : Test252SceSynthInvokeInvoke0State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test252SceSynthInvokeInvoke0Event : Event {
    data object ChildToParent : Test252SceSynthInvokeInvoke0Event
    sealed interface Error : Test252SceSynthInvokeInvoke0Event {
        data object Communication : Error
        data object Execution : Error
    }
    data object Timeout : Test252SceSynthInvokeInvoke0Event
}
// --- State Machine (W3C SCXML) ---

class Test252SceSynthInvokeInvoke0StateMachine(
) : StateMachineEngine<Test252SceSynthInvokeInvoke0State, Test252SceSynthInvokeInvoke0Event>() {

    override val initialState: Test252SceSynthInvokeInvoke0State = Test252SceSynthInvokeInvoke0State.Sub0

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = true

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = true

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: Test252SceSynthInvokeInvoke0State): Boolean = when (state) {
        is Test252SceSynthInvokeInvoke0State.SubFinal -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test252SceSynthInvokeInvoke0State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test252SceSynthInvokeInvoke0State, HistoryId>> =
            listOf(StateTarget(Test252SceSynthInvokeInvoke0State.Sub0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: sub0's transition 0, as the microstep reads it.
        val transitionSub0At0 = EnabledTransition<Test252SceSynthInvokeInvoke0State, HistoryId>(
            Test252SceSynthInvokeInvoke0State.Sub0,
            listOf(StateTarget(Test252SceSynthInvokeInvoke0State.SubFinal)),
            0,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test252SceSynthInvokeInvoke0State? = when (stateId) {
        "sub0" -> Test252SceSynthInvokeInvoke0State.Sub0
        "subFinal" -> Test252SceSynthInvokeInvoke0State.SubFinal
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test252SceSynthInvokeInvoke0State): String = when (state) {
        is Test252SceSynthInvokeInvoke0State.Sub0 -> "sub0"
        is Test252SceSynthInvokeInvoke0State.SubFinal -> "subFinal"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test252SceSynthInvokeInvoke0State): Int = when (state) {
        is Test252SceSynthInvokeInvoke0State.Sub0 -> 0
        is Test252SceSynthInvokeInvoke0State.SubFinal -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test252SceSynthInvokeInvoke0Event? = when (name) {
        "childToParent" -> Test252SceSynthInvokeInvoke0Event.ChildToParent
        "error.communication" -> Test252SceSynthInvokeInvoke0Event.Error.Communication
        "error.execution" -> Test252SceSynthInvokeInvoke0Event.Error.Execution
        "timeout" -> Test252SceSynthInvokeInvoke0Event.Timeout
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test252SceSynthInvokeInvoke0Event): String? = when (event) {
        is Test252SceSynthInvokeInvoke0Event.ChildToParent -> "childToParent"
        is Test252SceSynthInvokeInvoke0Event.Error.Communication -> "error.communication"
        is Test252SceSynthInvokeInvoke0Event.Error.Execution -> "error.execution"
        is Test252SceSynthInvokeInvoke0Event.Timeout -> "timeout"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test252SceSynthInvokeInvoke0State, event: Test252SceSynthInvokeInvoke0Event?): EnabledTransition<Test252SceSynthInvokeInvoke0State, HistoryId>? = when (state) {
        is Test252SceSynthInvokeInvoke0State.Sub0 -> firstEnabledTransitionOfSub0(state, event)
        else -> null
    }


    // sub0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfSub0(state: Test252SceSynthInvokeInvoke0State, event: Test252SceSynthInvokeInvoke0Event?): EnabledTransition<Test252SceSynthInvokeInvoke0State, HistoryId>? = when {
        event is Test252SceSynthInvokeInvoke0Event.Timeout -> TransitionsPart0.transitionSub0At0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test252.scxml:26 :: _machine
    override fun onEntry(state: Test252SceSynthInvokeInvoke0State, isDefaultEntry: Boolean) {
        when (state) {
            is Test252SceSynthInvokeInvoke0State.Sub0 -> onEntryOfSub0()
            is Test252SceSynthInvokeInvoke0State.SubFinal -> onEntryOfSubFinal()
        }
    }


    private fun onEntryOfSub0() {
                // SCE-MAP: test252.scxml:27 :: sub0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(500000L), Test252SceSynthInvokeInvoke0Event.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfSubFinal() {
                // SCE-MAP: test252.scxml:36 :: subFinal :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test252.scxml:26 :: _machine
    override fun onExit(state: Test252SceSynthInvokeInvoke0State) {
        when (state) {
            is Test252SceSynthInvokeInvoke0State.Sub0 -> onExitOfSub0()
            is Test252SceSynthInvokeInvoke0State.SubFinal -> onExitOfSubFinal()
        }
    }


    private fun onExitOfSub0() {
                // SCE-MAP: test252.scxml:27 :: sub0 :: _state_body
                // W3C SCXML 3.9: Onexit block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(Test252SceSynthInvokeInvoke0Event.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_1")
                return@send true
            }
            toParent("childToParent", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onExitOfSubFinal() {
                // SCE-MAP: test252.scxml:36 :: subFinal :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test252.scxml:26 :: _machine
    override fun executeTransitionContent(source: Test252SceSynthInvokeInvoke0State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
