// SCE-GENERATED — DO NOT EDIT
// source-hash: 5971d4cdbdb5e320deaaaed620820ab5e5853a55cff4dac98ebad23de51066de
// source: test193.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/193/test193.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test193.scxml:5 :: _machine

package com.sce.generated.test193

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test193State : State {
    data object Fail : Test193State
    data object Pass : Test193State
    data object S0 : Test193State
    data object S1 : Test193State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test193Event : Event {
    sealed interface Error : Test193Event {
        data object Execution : Error
    }
    data object Event1 : Test193Event
    data object Internal : Test193Event
    data object Timeout : Test193Event
}
// --- State Machine (W3C SCXML) ---

class Test193StateMachine(
) : StateMachineEngine<Test193State, Test193Event>() {

    override val initialState: Test193State = Test193State.S0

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
    override fun isFinalState(state: Test193State): Boolean = when (state) {
        is Test193State.Fail -> true
        is Test193State.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test193State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test193State, HistoryId>> =
            listOf(StateTarget(Test193State.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<Test193State, HistoryId>(
            Test193State.S0,
            listOf(StateTarget(Test193State.Fail)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<Test193State, HistoryId>(
            Test193State.S0,
            listOf(StateTarget(Test193State.S1)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 0, as the microstep reads it.
        val transitionS1At0 = EnabledTransition<Test193State, HistoryId>(
            Test193State.S1,
            listOf(StateTarget(Test193State.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 1, as the microstep reads it.
        val transitionS1At1 = EnabledTransition<Test193State, HistoryId>(
            Test193State.S1,
            listOf(StateTarget(Test193State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test193State? = when (stateId) {
        "fail" -> Test193State.Fail
        "pass" -> Test193State.Pass
        "s0" -> Test193State.S0
        "s1" -> Test193State.S1
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test193State): String = when (state) {
        is Test193State.Fail -> "fail"
        is Test193State.Pass -> "pass"
        is Test193State.S0 -> "s0"
        is Test193State.S1 -> "s1"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test193State): Int = when (state) {
        is Test193State.Fail -> 3
        is Test193State.Pass -> 2
        is Test193State.S0 -> 0
        is Test193State.S1 -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test193Event? = when (name) {
        "error.execution" -> Test193Event.Error.Execution
        "event1" -> Test193Event.Event1
        "internal" -> Test193Event.Internal
        "timeout" -> Test193Event.Timeout
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test193Event): String? = when (event) {
        is Test193Event.Error.Execution -> "error.execution"
        is Test193Event.Event1 -> "event1"
        is Test193Event.Internal -> "internal"
        is Test193Event.Timeout -> "timeout"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test193State, event: Test193Event?): EnabledTransition<Test193State, HistoryId>? = when (state) {
        is Test193State.S0 -> firstEnabledTransitionOfS0(state, event)
        is Test193State.S1 -> firstEnabledTransitionOfS1(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: Test193State, event: Test193Event?): EnabledTransition<Test193State, HistoryId>? = when {
        event is Test193Event.Event1 -> TransitionsPart0.transitionS0At0
        event is Test193Event.Internal -> TransitionsPart0.transitionS0At1
        else -> null
    }


    // s1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS1(state: Test193State, event: Test193Event?): EnabledTransition<Test193State, HistoryId>? = when {
        event is Test193Event.Event1 -> TransitionsPart0.transitionS1At0
        event is Test193Event.Timeout -> TransitionsPart0.transitionS1At1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test193.scxml:5 :: _machine
    override fun onEntry(state: Test193State, isDefaultEntry: Boolean) {
        when (state) {
            is Test193State.Fail -> onEntryOfFail()
            is Test193State.Pass -> onEntryOfPass()
            is Test193State.S0 -> onEntryOfS0()
            is Test193State.S1 -> onEntryOfS1()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: test193.scxml:27 :: fail :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: test193.scxml:26 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: test193.scxml:8 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: send to this session's external queue
            send(Test193Event.Internal, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: send to this session's external queue
            send(Test193Event.Event1, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_2", com.sce.runtime.SendHelper.delayTicksMs(1000000L), Test193Event.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_2", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfS1() {
                // SCE-MAP: test193.scxml:20 :: s1 :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test193.scxml:5 :: _machine
    override fun onExit(state: Test193State) {
        when (state) {
            is Test193State.Fail -> onExitOfFail()
            is Test193State.Pass -> onExitOfPass()
            is Test193State.S0 -> onExitOfS0()
            is Test193State.S1 -> onExitOfS1()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: test193.scxml:27 :: fail :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: test193.scxml:26 :: pass :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: test193.scxml:8 :: s0 :: _state_body
    }

    private fun onExitOfS1() {
                // SCE-MAP: test193.scxml:20 :: s1 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test193.scxml:5 :: _machine
    override fun executeTransitionContent(source: Test193State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
