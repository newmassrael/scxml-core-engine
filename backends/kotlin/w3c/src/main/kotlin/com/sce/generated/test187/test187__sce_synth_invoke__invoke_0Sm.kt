// SCE-GENERATED — DO NOT EDIT
// source-hash: abe784cd943e98e6446f7eda07f1631309596c26544b82c08fbbc8a3443ad9a4
// source: test187.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/187/test187.scxml#_invoke_0
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test187.scxml:17 :: _machine

package com.sce.generated.test187

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test187SceSynthInvokeInvoke0State : State {
    data object Sub0 : Test187SceSynthInvokeInvoke0State
    data object SubFinal : Test187SceSynthInvokeInvoke0State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test187SceSynthInvokeInvoke0Event : Event {
    data object ChildToParent : Test187SceSynthInvokeInvoke0Event
    sealed interface Error : Test187SceSynthInvokeInvoke0Event {
        data object Communication : Error
        data object Execution : Error
    }
}
// --- State Machine (W3C SCXML) ---

class Test187SceSynthInvokeInvoke0StateMachine(
) : StateMachineEngine<Test187SceSynthInvokeInvoke0State, Test187SceSynthInvokeInvoke0Event>() {

    override val initialState: Test187SceSynthInvokeInvoke0State = Test187SceSynthInvokeInvoke0State.Sub0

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
    override fun isFinalState(state: Test187SceSynthInvokeInvoke0State): Boolean = when (state) {
        is Test187SceSynthInvokeInvoke0State.SubFinal -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test187SceSynthInvokeInvoke0State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test187SceSynthInvokeInvoke0State, HistoryId>> =
            listOf(StateTarget(Test187SceSynthInvokeInvoke0State.Sub0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: sub0's transition 0, as the microstep reads it.
        val transitionSub0At0 = EnabledTransition<Test187SceSynthInvokeInvoke0State, HistoryId>(
            Test187SceSynthInvokeInvoke0State.Sub0,
            listOf(StateTarget(Test187SceSynthInvokeInvoke0State.SubFinal)),
            0,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test187SceSynthInvokeInvoke0State? = when (stateId) {
        "sub0" -> Test187SceSynthInvokeInvoke0State.Sub0
        "subFinal" -> Test187SceSynthInvokeInvoke0State.SubFinal
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test187SceSynthInvokeInvoke0State): String = when (state) {
        is Test187SceSynthInvokeInvoke0State.Sub0 -> "sub0"
        is Test187SceSynthInvokeInvoke0State.SubFinal -> "subFinal"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test187SceSynthInvokeInvoke0State): Int = when (state) {
        is Test187SceSynthInvokeInvoke0State.Sub0 -> 0
        is Test187SceSynthInvokeInvoke0State.SubFinal -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test187SceSynthInvokeInvoke0Event? = when (name) {
        "childToParent" -> Test187SceSynthInvokeInvoke0Event.ChildToParent
        "error.communication" -> Test187SceSynthInvokeInvoke0Event.Error.Communication
        "error.execution" -> Test187SceSynthInvokeInvoke0Event.Error.Execution
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test187SceSynthInvokeInvoke0Event): String? = when (event) {
        is Test187SceSynthInvokeInvoke0Event.ChildToParent -> "childToParent"
        is Test187SceSynthInvokeInvoke0Event.Error.Communication -> "error.communication"
        is Test187SceSynthInvokeInvoke0Event.Error.Execution -> "error.execution"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test187SceSynthInvokeInvoke0State, event: Test187SceSynthInvokeInvoke0Event?): EnabledTransition<Test187SceSynthInvokeInvoke0State, HistoryId>? = when (state) {
        is Test187SceSynthInvokeInvoke0State.Sub0 -> firstEnabledTransitionOfSub0(state, event)
        else -> null
    }


    // sub0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfSub0(state: Test187SceSynthInvokeInvoke0State, event: Test187SceSynthInvokeInvoke0Event?): EnabledTransition<Test187SceSynthInvokeInvoke0State, HistoryId>? = when {
        event == null -> TransitionsPart0.transitionSub0At0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test187.scxml:17 :: _machine
    override fun onEntry(state: Test187SceSynthInvokeInvoke0State, isDefaultEntry: Boolean) {
        when (state) {
            is Test187SceSynthInvokeInvoke0State.Sub0 -> onEntryOfSub0()
            is Test187SceSynthInvokeInvoke0State.SubFinal -> onEntryOfSubFinal()
        }
    }


    private fun onEntryOfSub0() {
                // SCE-MAP: test187.scxml:18 :: sub0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test187): Delayed send to parent — cancelled when child stops
            scheduleParentSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(500000L), "childToParent", sendData, Test187SceSynthInvokeInvoke0Event.Error.Communication)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfSubFinal() {
                // SCE-MAP: test187.scxml:24 :: subFinal :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test187.scxml:17 :: _machine
    override fun onExit(state: Test187SceSynthInvokeInvoke0State) {
        when (state) {
            is Test187SceSynthInvokeInvoke0State.Sub0 -> onExitOfSub0()
            is Test187SceSynthInvokeInvoke0State.SubFinal -> onExitOfSubFinal()
        }
    }


    private fun onExitOfSub0() {
                // SCE-MAP: test187.scxml:18 :: sub0 :: _state_body
    }

    private fun onExitOfSubFinal() {
                // SCE-MAP: test187.scxml:24 :: subFinal :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test187.scxml:17 :: _machine
    override fun executeTransitionContent(source: Test187SceSynthInvokeInvoke0State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
