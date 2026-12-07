// SCE-GENERATED — DO NOT EDIT
// source-hash: 830b289f80d91dc5d572815c7cc65d24d654428511fa200c1077c009c1ba9b91
// source: late_tick_honours_cancel.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/late_tick_honours_cancel/late_tick_honours_cancel.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: late_tick_honours_cancel.scxml:39 :: _machine

package com.sce.integration.late_tick_honours_cancel

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface LateTickHonoursCancelState : State {
    data object Active : LateTickHonoursCancelState
    data object CancelLost : LateTickHonoursCancelState
    data object Pass : LateTickHonoursCancelState
    data object Waiting : LateTickHonoursCancelState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface LateTickHonoursCancelEvent : Event {
    sealed interface Error : LateTickHonoursCancelEvent {
        data object Execution : Error
    }
    data object Finish : LateTickHonoursCancelEvent
    data object Poke : LateTickHonoursCancelEvent
    data object Settle : LateTickHonoursCancelEvent
}
// --- State Machine (W3C SCXML) ---

class LateTickHonoursCancelStateMachine(
) : StateMachineEngine<LateTickHonoursCancelState, LateTickHonoursCancelEvent>() {

    override val initialState: LateTickHonoursCancelState = LateTickHonoursCancelState.Waiting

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
    override fun isFinalState(state: LateTickHonoursCancelState): Boolean = when (state) {
        is LateTickHonoursCancelState.CancelLost -> true
        is LateTickHonoursCancelState.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<LateTickHonoursCancelState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<LateTickHonoursCancelState, HistoryId>> =
            listOf(StateTarget(LateTickHonoursCancelState.Waiting))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: active's transition 0, as the microstep reads it.
        val transitionActiveAt0 = EnabledTransition<LateTickHonoursCancelState, HistoryId>(
            LateTickHonoursCancelState.Active,
            listOf(StateTarget(LateTickHonoursCancelState.CancelLost)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: active's transition 1, as the microstep reads it.
        val transitionActiveAt1 = EnabledTransition<LateTickHonoursCancelState, HistoryId>(
            LateTickHonoursCancelState.Active,
            listOf(StateTarget(LateTickHonoursCancelState.Pass)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: waiting's transition 0, as the microstep reads it.
        val transitionWaitingAt0 = EnabledTransition<LateTickHonoursCancelState, HistoryId>(
            LateTickHonoursCancelState.Waiting,
            listOf(StateTarget(LateTickHonoursCancelState.Active)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: waiting's transition 1, as the microstep reads it.
        val transitionWaitingAt1 = EnabledTransition<LateTickHonoursCancelState, HistoryId>(
            LateTickHonoursCancelState.Waiting,
            listOf(StateTarget(LateTickHonoursCancelState.CancelLost)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): LateTickHonoursCancelState? = when (stateId) {
        "active" -> LateTickHonoursCancelState.Active
        "cancelLost" -> LateTickHonoursCancelState.CancelLost
        "pass" -> LateTickHonoursCancelState.Pass
        "waiting" -> LateTickHonoursCancelState.Waiting
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: LateTickHonoursCancelState): String = when (state) {
        is LateTickHonoursCancelState.Active -> "active"
        is LateTickHonoursCancelState.CancelLost -> "cancelLost"
        is LateTickHonoursCancelState.Pass -> "pass"
        is LateTickHonoursCancelState.Waiting -> "waiting"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: LateTickHonoursCancelState): Int = when (state) {
        is LateTickHonoursCancelState.Active -> 1
        is LateTickHonoursCancelState.CancelLost -> 3
        is LateTickHonoursCancelState.Pass -> 2
        is LateTickHonoursCancelState.Waiting -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): LateTickHonoursCancelEvent? = when (name) {
        "error.execution" -> LateTickHonoursCancelEvent.Error.Execution
        "finish" -> LateTickHonoursCancelEvent.Finish
        "poke" -> LateTickHonoursCancelEvent.Poke
        "settle" -> LateTickHonoursCancelEvent.Settle
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: LateTickHonoursCancelEvent): String? = when (event) {
        is LateTickHonoursCancelEvent.Error.Execution -> "error.execution"
        is LateTickHonoursCancelEvent.Finish -> "finish"
        is LateTickHonoursCancelEvent.Poke -> "poke"
        is LateTickHonoursCancelEvent.Settle -> "settle"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: LateTickHonoursCancelState, event: LateTickHonoursCancelEvent?): EnabledTransition<LateTickHonoursCancelState, HistoryId>? = when (state) {
        is LateTickHonoursCancelState.Active -> firstEnabledTransitionOfActive(state, event)
        is LateTickHonoursCancelState.Waiting -> firstEnabledTransitionOfWaiting(state, event)
        else -> null
    }


    // active's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfActive(state: LateTickHonoursCancelState, event: LateTickHonoursCancelEvent?): EnabledTransition<LateTickHonoursCancelState, HistoryId>? = when {
        event is LateTickHonoursCancelEvent.Settle -> TransitionsPart0.transitionActiveAt0
        event is LateTickHonoursCancelEvent.Finish -> TransitionsPart0.transitionActiveAt1
        else -> null
    }


    // waiting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWaiting(state: LateTickHonoursCancelState, event: LateTickHonoursCancelEvent?): EnabledTransition<LateTickHonoursCancelState, HistoryId>? = when {
        event is LateTickHonoursCancelEvent.Poke -> TransitionsPart0.transitionWaitingAt0
        event is LateTickHonoursCancelEvent.Settle -> TransitionsPart0.transitionWaitingAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: late_tick_honours_cancel.scxml:39 :: _machine
    override fun onEntry(state: LateTickHonoursCancelState, isDefaultEntry: Boolean) {
        when (state) {
            is LateTickHonoursCancelState.Active -> onEntryOfActive()
            is LateTickHonoursCancelState.CancelLost -> onEntryOfCancelLost()
            is LateTickHonoursCancelState.Pass -> onEntryOfPass()
            is LateTickHonoursCancelState.Waiting -> onEntryOfWaiting()
        }
    }


    private fun onEntryOfActive() {
                // SCE-MAP: late_tick_honours_cancel.scxml:50 :: active :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            cancelSend("s1")


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_1", com.sce.runtime.SendHelper.delayTicksMs(100000L), LateTickHonoursCancelEvent.Finish, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfCancelLost() {
                // SCE-MAP: late_tick_honours_cancel.scxml:59 :: cancelLost :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: late_tick_honours_cancel.scxml:58 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfWaiting() {
                // SCE-MAP: late_tick_honours_cancel.scxml:42 :: waiting :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("s1", com.sce.runtime.SendHelper.delayTicksMs(200000L), LateTickHonoursCancelEvent.Settle, EventMetadata.sentBy(sessionId, sendId = "s1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(100000L), LateTickHonoursCancelEvent.Poke, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: late_tick_honours_cancel.scxml:39 :: _machine
    override fun onExit(state: LateTickHonoursCancelState) {
        when (state) {
            is LateTickHonoursCancelState.Active -> onExitOfActive()
            is LateTickHonoursCancelState.CancelLost -> onExitOfCancelLost()
            is LateTickHonoursCancelState.Pass -> onExitOfPass()
            is LateTickHonoursCancelState.Waiting -> onExitOfWaiting()
        }
    }


    private fun onExitOfActive() {
                // SCE-MAP: late_tick_honours_cancel.scxml:50 :: active :: _state_body
    }

    private fun onExitOfCancelLost() {
                // SCE-MAP: late_tick_honours_cancel.scxml:59 :: cancelLost :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: late_tick_honours_cancel.scxml:58 :: pass :: _state_body
    }

    private fun onExitOfWaiting() {
                // SCE-MAP: late_tick_honours_cancel.scxml:42 :: waiting :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: late_tick_honours_cancel.scxml:39 :: _machine
    override fun executeTransitionContent(source: LateTickHonoursCancelState, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
