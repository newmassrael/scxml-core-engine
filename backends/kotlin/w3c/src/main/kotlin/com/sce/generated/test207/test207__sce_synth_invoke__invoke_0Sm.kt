// SCE-GENERATED — DO NOT EDIT
// source-hash: 6d8e0a9d75431e425bad23ef754eee8c8569793ba86d6fbbe4185dbac74de850
// source: test207.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/207/test207.scxml#_invoke_0
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test207.scxml:22 :: _machine

package com.sce.generated.test207

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test207SceSynthInvokeInvoke0State : State {
    data object Sub0 : Test207SceSynthInvokeInvoke0State
    data object SubFinal : Test207SceSynthInvokeInvoke0State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test207SceSynthInvokeInvoke0Event : Event {
    data object Wildcard : Test207SceSynthInvokeInvoke0Event
    data object ChildToParent : Test207SceSynthInvokeInvoke0Event
    sealed interface Error : Test207SceSynthInvokeInvoke0Event {
        data object Communication : Error
        data object Execution : Error
    }
    data object Event1 : Test207SceSynthInvokeInvoke0Event
    data object Event2 : Test207SceSynthInvokeInvoke0Event
    data object Fail : Test207SceSynthInvokeInvoke0Event
    data object Pass : Test207SceSynthInvokeInvoke0Event
}
// --- State Machine (W3C SCXML) ---

class Test207SceSynthInvokeInvoke0StateMachine(
) : StateMachineEngine<Test207SceSynthInvokeInvoke0State, Test207SceSynthInvokeInvoke0Event>() {

    override val initialState: Test207SceSynthInvokeInvoke0State = Test207SceSynthInvokeInvoke0State.Sub0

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
    override fun isFinalState(state: Test207SceSynthInvokeInvoke0State): Boolean = when (state) {
        is Test207SceSynthInvokeInvoke0State.SubFinal -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test207SceSynthInvokeInvoke0State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test207SceSynthInvokeInvoke0State, HistoryId>> =
            listOf(StateTarget(Test207SceSynthInvokeInvoke0State.Sub0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: sub0's transition 0, as the microstep reads it.
        val transitionSub0At0 = EnabledTransition<Test207SceSynthInvokeInvoke0State, HistoryId>(
            Test207SceSynthInvokeInvoke0State.Sub0,
            listOf(StateTarget(Test207SceSynthInvokeInvoke0State.SubFinal)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: sub0's transition 1, as the microstep reads it.
        val transitionSub0At1 = EnabledTransition<Test207SceSynthInvokeInvoke0State, HistoryId>(
            Test207SceSynthInvokeInvoke0State.Sub0,
            listOf(StateTarget(Test207SceSynthInvokeInvoke0State.SubFinal)),
            1,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test207SceSynthInvokeInvoke0State? = when (stateId) {
        "sub0" -> Test207SceSynthInvokeInvoke0State.Sub0
        "subFinal" -> Test207SceSynthInvokeInvoke0State.SubFinal
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test207SceSynthInvokeInvoke0State): String = when (state) {
        is Test207SceSynthInvokeInvoke0State.Sub0 -> "sub0"
        is Test207SceSynthInvokeInvoke0State.SubFinal -> "subFinal"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test207SceSynthInvokeInvoke0State): Int = when (state) {
        is Test207SceSynthInvokeInvoke0State.Sub0 -> 0
        is Test207SceSynthInvokeInvoke0State.SubFinal -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test207SceSynthInvokeInvoke0Event? = when (name) {
        "childToParent" -> Test207SceSynthInvokeInvoke0Event.ChildToParent
        "error.communication" -> Test207SceSynthInvokeInvoke0Event.Error.Communication
        "error.execution" -> Test207SceSynthInvokeInvoke0Event.Error.Execution
        "event1" -> Test207SceSynthInvokeInvoke0Event.Event1
        "event2" -> Test207SceSynthInvokeInvoke0Event.Event2
        "fail" -> Test207SceSynthInvokeInvoke0Event.Fail
        "pass" -> Test207SceSynthInvokeInvoke0Event.Pass
        "*" -> Test207SceSynthInvokeInvoke0Event.Wildcard
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test207SceSynthInvokeInvoke0Event): String? = when (event) {
        is Test207SceSynthInvokeInvoke0Event.ChildToParent -> "childToParent"
        is Test207SceSynthInvokeInvoke0Event.Error.Communication -> "error.communication"
        is Test207SceSynthInvokeInvoke0Event.Error.Execution -> "error.execution"
        is Test207SceSynthInvokeInvoke0Event.Event1 -> "event1"
        is Test207SceSynthInvokeInvoke0Event.Event2 -> "event2"
        is Test207SceSynthInvokeInvoke0Event.Fail -> "fail"
        is Test207SceSynthInvokeInvoke0Event.Pass -> "pass"
        is Test207SceSynthInvokeInvoke0Event.Wildcard -> "*"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test207SceSynthInvokeInvoke0State, event: Test207SceSynthInvokeInvoke0Event?): EnabledTransition<Test207SceSynthInvokeInvoke0State, HistoryId>? = when (state) {
        is Test207SceSynthInvokeInvoke0State.Sub0 -> firstEnabledTransitionOfSub0(state, event)
        else -> null
    }


    // sub0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfSub0(state: Test207SceSynthInvokeInvoke0State, event: Test207SceSynthInvokeInvoke0Event?): EnabledTransition<Test207SceSynthInvokeInvoke0State, HistoryId>? = when {
        event is Test207SceSynthInvokeInvoke0Event.Event1 -> TransitionsPart0.transitionSub0At0
        event != null -> TransitionsPart0.transitionSub0At1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test207.scxml:22 :: _machine
    override fun onEntry(state: Test207SceSynthInvokeInvoke0State, isDefaultEntry: Boolean) {
        when (state) {
            is Test207SceSynthInvokeInvoke0State.Sub0 -> onEntryOfSub0()
            is Test207SceSynthInvokeInvoke0State.SubFinal -> onEntryOfSubFinal()
        }
    }


    private fun onEntryOfSub0() {
                // SCE-MAP: test207.scxml:23 :: sub0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("foo", com.sce.runtime.SendHelper.delayTicksMs(1000000L), Test207SceSynthInvokeInvoke0Event.Event1, EventMetadata.sentBy(sessionId, sendId = "foo", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_2", com.sce.runtime.SendHelper.delayTicksMs(1500000L), Test207SceSynthInvokeInvoke0Event.Event2, EventMetadata.sentBy(sessionId, sendId = "__send_2", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(Test207SceSynthInvokeInvoke0Event.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_3")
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

    private fun onEntryOfSubFinal() {
                // SCE-MAP: test207.scxml:38 :: subFinal :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test207.scxml:22 :: _machine
    override fun onExit(state: Test207SceSynthInvokeInvoke0State) {
        when (state) {
            is Test207SceSynthInvokeInvoke0State.Sub0 -> onExitOfSub0()
            is Test207SceSynthInvokeInvoke0State.SubFinal -> onExitOfSubFinal()
        }
    }


    private fun onExitOfSub0() {
                // SCE-MAP: test207.scxml:23 :: sub0 :: _state_body
    }

    private fun onExitOfSubFinal() {
                // SCE-MAP: test207.scxml:38 :: subFinal :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test207.scxml:22 :: _machine
    override fun executeTransitionContent(source: Test207SceSynthInvokeInvoke0State, transitionIndex: Int) {
        when (source) {
            is Test207SceSynthInvokeInvoke0State.Sub0 -> transitionContentOfSub0(transitionIndex)
            else -> {}
        }
    }


    // The content of `sub0`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfSub0(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfSub0At0()
            1 -> transitionContentOfSub0At1()
            else -> {}
        }
    }


    private fun transitionContentOfSub0At0() {
                // SCE-MAP: test207.scxml:30 :: sub0 :: _transition_0


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(Test207SceSynthInvokeInvoke0Event.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_0")
                return@send true
            }
            toParent("pass", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfSub0At1() {
                // SCE-MAP: test207.scxml:33 :: sub0 :: _transition_1


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(Test207SceSynthInvokeInvoke0Event.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_1")
                return@send true
            }
            toParent("fail", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }
}
