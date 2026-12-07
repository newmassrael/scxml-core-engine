// SCE-GENERATED — DO NOT EDIT
// source-hash: 4eee16db5e4c4c3d0211efe7fb9e17e8e1a7fc12225ed129e50a5f086491b1a5
// source: statechart_delayed_host_send.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/host_processor/statechart_delayed_host_send.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: statechart_delayed_host_send.scxml:55 :: _machine

package com.sce.integration.statechart_delayed_host_send

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StatechartDelayedHostSendState : State {
    data object Armed : StatechartDelayedHostSendState
    data object Cancelling : StatechartDelayedHostSendState
    data object CancelLost : StatechartDelayedHostSendState
    data object CancelPending : StatechartDelayedHostSendState
    data object Pass : StatechartDelayedHostSendState
    data object TooEarly : StatechartDelayedHostSendState
    data object Unserved : StatechartDelayedHostSendState
    data object Waiting : StatechartDelayedHostSendState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StatechartDelayedHostSendEvent : Event {
    sealed interface Error : StatechartDelayedHostSendEvent {
        data object Execution : Error
    }
    data object Finish : StatechartDelayedHostSendEvent
    data object Probe : StatechartDelayedHostSendEvent
    data object Settle : StatechartDelayedHostSendEvent
    sealed interface Turn : StatechartDelayedHostSendEvent {
        data object Done : Turn
    }
    sealed interface Watch : StatechartDelayedHostSendEvent {
        data object Turn : Watch
    }
}
// --- State Machine (W3C SCXML) ---

class StatechartDelayedHostSendStateMachine(
) : StateMachineEngine<StatechartDelayedHostSendState, StatechartDelayedHostSendEvent>() {

    override val initialState: StatechartDelayedHostSendState = StatechartDelayedHostSendState.Waiting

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
    override fun isFinalState(state: StatechartDelayedHostSendState): Boolean = when (state) {
        is StatechartDelayedHostSendState.CancelLost -> true
        is StatechartDelayedHostSendState.Pass -> true
        is StatechartDelayedHostSendState.TooEarly -> true
        is StatechartDelayedHostSendState.Unserved -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StatechartDelayedHostSendState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StatechartDelayedHostSendState, HistoryId>> =
            listOf(StateTarget(StatechartDelayedHostSendState.Waiting))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: armed's transition 0, as the microstep reads it.
        val transitionArmedAt0 = EnabledTransition<StatechartDelayedHostSendState, HistoryId>(
            StatechartDelayedHostSendState.Armed,
            listOf(StateTarget(StatechartDelayedHostSendState.Cancelling)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: armed's transition 1, as the microstep reads it.
        val transitionArmedAt1 = EnabledTransition<StatechartDelayedHostSendState, HistoryId>(
            StatechartDelayedHostSendState.Armed,
            listOf(StateTarget(StatechartDelayedHostSendState.Unserved)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: cancelPending's transition 0, as the microstep reads it.
        val transitionCancelPendingAt0 = EnabledTransition<StatechartDelayedHostSendState, HistoryId>(
            StatechartDelayedHostSendState.CancelPending,
            listOf(StateTarget(StatechartDelayedHostSendState.CancelLost)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: cancelPending's transition 1, as the microstep reads it.
        val transitionCancelPendingAt1 = EnabledTransition<StatechartDelayedHostSendState, HistoryId>(
            StatechartDelayedHostSendState.CancelPending,
            listOf(StateTarget(StatechartDelayedHostSendState.Pass)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: cancelling's transition 0, as the microstep reads it.
        val transitionCancellingAt0 = EnabledTransition<StatechartDelayedHostSendState, HistoryId>(
            StatechartDelayedHostSendState.Cancelling,
            listOf(StateTarget(StatechartDelayedHostSendState.CancelPending)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: cancelling's transition 1, as the microstep reads it.
        val transitionCancellingAt1 = EnabledTransition<StatechartDelayedHostSendState, HistoryId>(
            StatechartDelayedHostSendState.Cancelling,
            listOf(StateTarget(StatechartDelayedHostSendState.CancelLost)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: waiting's transition 0, as the microstep reads it.
        val transitionWaitingAt0 = EnabledTransition<StatechartDelayedHostSendState, HistoryId>(
            StatechartDelayedHostSendState.Waiting,
            listOf(StateTarget(StatechartDelayedHostSendState.TooEarly)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: waiting's transition 1, as the microstep reads it.
        val transitionWaitingAt1 = EnabledTransition<StatechartDelayedHostSendState, HistoryId>(
            StatechartDelayedHostSendState.Waiting,
            listOf(StateTarget(StatechartDelayedHostSendState.Armed)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StatechartDelayedHostSendState? = when (stateId) {
        "armed" -> StatechartDelayedHostSendState.Armed
        "cancelling" -> StatechartDelayedHostSendState.Cancelling
        "cancelLost" -> StatechartDelayedHostSendState.CancelLost
        "cancelPending" -> StatechartDelayedHostSendState.CancelPending
        "pass" -> StatechartDelayedHostSendState.Pass
        "tooEarly" -> StatechartDelayedHostSendState.TooEarly
        "unserved" -> StatechartDelayedHostSendState.Unserved
        "waiting" -> StatechartDelayedHostSendState.Waiting
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StatechartDelayedHostSendState): String = when (state) {
        is StatechartDelayedHostSendState.Armed -> "armed"
        is StatechartDelayedHostSendState.Cancelling -> "cancelling"
        is StatechartDelayedHostSendState.CancelLost -> "cancelLost"
        is StatechartDelayedHostSendState.CancelPending -> "cancelPending"
        is StatechartDelayedHostSendState.Pass -> "pass"
        is StatechartDelayedHostSendState.TooEarly -> "tooEarly"
        is StatechartDelayedHostSendState.Unserved -> "unserved"
        is StatechartDelayedHostSendState.Waiting -> "waiting"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StatechartDelayedHostSendState): Int = when (state) {
        is StatechartDelayedHostSendState.Armed -> 1
        is StatechartDelayedHostSendState.Cancelling -> 2
        is StatechartDelayedHostSendState.CancelLost -> 6
        is StatechartDelayedHostSendState.CancelPending -> 3
        is StatechartDelayedHostSendState.Pass -> 4
        is StatechartDelayedHostSendState.TooEarly -> 5
        is StatechartDelayedHostSendState.Unserved -> 7
        is StatechartDelayedHostSendState.Waiting -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StatechartDelayedHostSendEvent? = when (name) {
        "error.execution" -> StatechartDelayedHostSendEvent.Error.Execution
        "finish" -> StatechartDelayedHostSendEvent.Finish
        "probe" -> StatechartDelayedHostSendEvent.Probe
        "settle" -> StatechartDelayedHostSendEvent.Settle
        "turn.done" -> StatechartDelayedHostSendEvent.Turn.Done
        "watch.turn" -> StatechartDelayedHostSendEvent.Watch.Turn
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StatechartDelayedHostSendEvent): String? = when (event) {
        is StatechartDelayedHostSendEvent.Error.Execution -> "error.execution"
        is StatechartDelayedHostSendEvent.Finish -> "finish"
        is StatechartDelayedHostSendEvent.Probe -> "probe"
        is StatechartDelayedHostSendEvent.Settle -> "settle"
        is StatechartDelayedHostSendEvent.Turn.Done -> "turn.done"
        is StatechartDelayedHostSendEvent.Watch.Turn -> "watch.turn"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StatechartDelayedHostSendState, event: StatechartDelayedHostSendEvent?): EnabledTransition<StatechartDelayedHostSendState, HistoryId>? = when (state) {
        is StatechartDelayedHostSendState.Armed -> firstEnabledTransitionOfArmed(state, event)
        is StatechartDelayedHostSendState.Cancelling -> firstEnabledTransitionOfCancelling(state, event)
        is StatechartDelayedHostSendState.CancelPending -> firstEnabledTransitionOfCancelPending(state, event)
        is StatechartDelayedHostSendState.Waiting -> firstEnabledTransitionOfWaiting(state, event)
        else -> null
    }


    // armed's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfArmed(state: StatechartDelayedHostSendState, event: StatechartDelayedHostSendEvent?): EnabledTransition<StatechartDelayedHostSendState, HistoryId>? = when {
        event is StatechartDelayedHostSendEvent.Turn.Done -> TransitionsPart0.transitionArmedAt0
        event is StatechartDelayedHostSendEvent.Error.Execution -> TransitionsPart0.transitionArmedAt1
        else -> null
    }


    // cancelling's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfCancelling(state: StatechartDelayedHostSendState, event: StatechartDelayedHostSendEvent?): EnabledTransition<StatechartDelayedHostSendState, HistoryId>? = when {
        event is StatechartDelayedHostSendEvent.Settle -> TransitionsPart0.transitionCancellingAt0
        event is StatechartDelayedHostSendEvent.Turn.Done -> TransitionsPart0.transitionCancellingAt1
        else -> null
    }


    // cancelPending's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfCancelPending(state: StatechartDelayedHostSendState, event: StatechartDelayedHostSendEvent?): EnabledTransition<StatechartDelayedHostSendState, HistoryId>? = when {
        event is StatechartDelayedHostSendEvent.Turn.Done -> TransitionsPart0.transitionCancelPendingAt0
        event is StatechartDelayedHostSendEvent.Finish -> TransitionsPart0.transitionCancelPendingAt1
        else -> null
    }


    // waiting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWaiting(state: StatechartDelayedHostSendState, event: StatechartDelayedHostSendEvent?): EnabledTransition<StatechartDelayedHostSendState, HistoryId>? = when {
        event is StatechartDelayedHostSendEvent.Turn.Done -> TransitionsPart0.transitionWaitingAt0
        event is StatechartDelayedHostSendEvent.Probe -> TransitionsPart0.transitionWaitingAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: statechart_delayed_host_send.scxml:55 :: _machine
    override fun onEntry(state: StatechartDelayedHostSendState, isDefaultEntry: Boolean) {
        when (state) {
            is StatechartDelayedHostSendState.Armed -> onEntryOfArmed()
            is StatechartDelayedHostSendState.Cancelling -> onEntryOfCancelling()
            is StatechartDelayedHostSendState.CancelLost -> onEntryOfCancelLost()
            is StatechartDelayedHostSendState.CancelPending -> onEntryOfCancelPending()
            is StatechartDelayedHostSendState.Pass -> onEntryOfPass()
            is StatechartDelayedHostSendState.TooEarly -> onEntryOfTooEarly()
            is StatechartDelayedHostSendState.Unserved -> onEntryOfUnserved()
            is StatechartDelayedHostSendState.Waiting -> onEntryOfWaiting()
        }
    }


    private fun onEntryOfArmed() {
                // SCE-MAP: statechart_delayed_host_send.scxml:70 :: armed :: _state_body
    }

    private fun onEntryOfCancelling() {
                // SCE-MAP: statechart_delayed_host_send.scxml:81 :: cancelling :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            // W3C SCXML 6.2.5: "x-sce-host" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "x-sce-host",
                eventName = "watch.turn",
                target = "",
                content = "",
                params = sendWireParams,
                sendId = "h2",
                eventData = sendData,
                // SCE_MESH.md §mesh-10.7: the invokeid of the event being
                // processed now, carried back out as a W3C child's send to its
                // parent carries it (§scxml-6.4.1).
                invokeId = currentEventMetadata.invokeId
            )
            // W3C SCXML 6.2.4: a `delay` is a property of the SEND, not of the
            // processor it named. The engine performs the act from its
            // scheduler drain at the deadline, including the W3C SCXML 6.2
            // report for an act nobody performed. W3C SCXML 6.3: it lands in
            // the delayed-send queue under the send id, so a `<cancel>`
            // reaches it and the host never sees the act.
            scheduleHostSend("h2", com.sce.runtime.SendHelper.delayTicksMs(200000L), hostRequest)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_2", com.sce.runtime.SendHelper.delayTicksMs(100000L), StatechartDelayedHostSendEvent.Settle, EventMetadata.sentBy(sessionId, sendId = "__send_2", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfCancelLost() {
                // SCE-MAP: statechart_delayed_host_send.scxml:101 :: cancelLost :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfCancelPending() {
                // SCE-MAP: statechart_delayed_host_send.scxml:90 :: cancelPending :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            cancelSend("h2")


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_3", com.sce.runtime.SendHelper.delayTicksMs(200000L), StatechartDelayedHostSendEvent.Finish, EventMetadata.sentBy(sessionId, sendId = "__send_3", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfPass() {
                // SCE-MAP: statechart_delayed_host_send.scxml:99 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfTooEarly() {
                // SCE-MAP: statechart_delayed_host_send.scxml:100 :: tooEarly :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfUnserved() {
                // SCE-MAP: statechart_delayed_host_send.scxml:102 :: unserved :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfWaiting() {
                // SCE-MAP: statechart_delayed_host_send.scxml:59 :: waiting :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            // W3C SCXML 6.2.5: "x-sce-host" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "x-sce-host",
                eventName = "watch.turn",
                target = "",
                content = "",
                params = sendWireParams,
                sendId = "__send_0",
                eventData = sendData,
                // SCE_MESH.md §mesh-10.7: the invokeid of the event being
                // processed now, carried back out as a W3C child's send to its
                // parent carries it (§scxml-6.4.1).
                invokeId = currentEventMetadata.invokeId
            )
            // W3C SCXML 6.2.4: a `delay` is a property of the SEND, not of the
            // processor it named. The engine performs the act from its
            // scheduler drain at the deadline, including the W3C SCXML 6.2
            // report for an act nobody performed. W3C SCXML 6.3: it lands in
            // the delayed-send queue under the send id, so a `<cancel>`
            // reaches it and the host never sees the act.
            scheduleHostSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(200000L), hostRequest)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_1", com.sce.runtime.SendHelper.delayTicksMs(100000L), StatechartDelayedHostSendEvent.Probe, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: statechart_delayed_host_send.scxml:55 :: _machine
    override fun onExit(state: StatechartDelayedHostSendState) {
        when (state) {
            is StatechartDelayedHostSendState.Armed -> onExitOfArmed()
            is StatechartDelayedHostSendState.Cancelling -> onExitOfCancelling()
            is StatechartDelayedHostSendState.CancelLost -> onExitOfCancelLost()
            is StatechartDelayedHostSendState.CancelPending -> onExitOfCancelPending()
            is StatechartDelayedHostSendState.Pass -> onExitOfPass()
            is StatechartDelayedHostSendState.TooEarly -> onExitOfTooEarly()
            is StatechartDelayedHostSendState.Unserved -> onExitOfUnserved()
            is StatechartDelayedHostSendState.Waiting -> onExitOfWaiting()
        }
    }


    private fun onExitOfArmed() {
                // SCE-MAP: statechart_delayed_host_send.scxml:70 :: armed :: _state_body
    }

    private fun onExitOfCancelling() {
                // SCE-MAP: statechart_delayed_host_send.scxml:81 :: cancelling :: _state_body
    }

    private fun onExitOfCancelLost() {
                // SCE-MAP: statechart_delayed_host_send.scxml:101 :: cancelLost :: _state_body
    }

    private fun onExitOfCancelPending() {
                // SCE-MAP: statechart_delayed_host_send.scxml:90 :: cancelPending :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: statechart_delayed_host_send.scxml:99 :: pass :: _state_body
    }

    private fun onExitOfTooEarly() {
                // SCE-MAP: statechart_delayed_host_send.scxml:100 :: tooEarly :: _state_body
    }

    private fun onExitOfUnserved() {
                // SCE-MAP: statechart_delayed_host_send.scxml:102 :: unserved :: _state_body
    }

    private fun onExitOfWaiting() {
                // SCE-MAP: statechart_delayed_host_send.scxml:59 :: waiting :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: statechart_delayed_host_send.scxml:55 :: _machine
    override fun executeTransitionContent(source: StatechartDelayedHostSendState, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
