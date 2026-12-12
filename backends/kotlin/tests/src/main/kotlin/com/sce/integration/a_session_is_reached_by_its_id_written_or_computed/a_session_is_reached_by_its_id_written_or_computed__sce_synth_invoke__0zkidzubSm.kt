// SCE-GENERATED — DO NOT EDIT
// source-hash: 4b5058df4ff33826000bf001294793953fe3b7a01a4b33834577b276203f74e7
// source: a_session_is_reached_by_its_id_written_or_computed.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_session_is_reached_by_its_id_written_or_computed/a_session_is_reached_by_its_id_written_or_computed.scxml#kidB
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:123 :: _machine

package com.sce.integration.a_session_is_reached_by_its_id_written_or_computed

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState : State {
    data object Wait : ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent : Event {
    sealed interface Error : ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object HelloB : ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent
    data object Lost : ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent
    data object SiblingReached : ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent
}
// --- State Machine (W3C SCXML) ---

class ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubStateMachine(
) : StateMachineEngine<ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent>() {

    override val initialState: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState = ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = false

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = true

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, HistoryId>> =
            listOf(StateTarget(ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: wait's transition 0, as the microstep reads it.
        val transitionWaitAt0 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState? = when (stateId) {
        "wait" -> ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState): String = when (state) {
        is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait -> "wait"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState): Int = when (state) {
        is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent? = when (name) {
        "error.communication" -> ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.Error.Communication
        "error.execution" -> ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.Error.Execution
        "helloB" -> ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.HelloB
        "lost" -> ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.Lost
        "siblingReached" -> ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.SiblingReached
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent): String? = when (event) {
        is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.Error.Communication -> "error.communication"
        is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.Error.Execution -> "error.execution"
        is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.HelloB -> "helloB"
        is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.Lost -> "lost"
        is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.SiblingReached -> "siblingReached"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, event: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent?): EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, HistoryId>? = when (state) {
        is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait -> firstEnabledTransitionOfWait(state, event)
    }


    // wait's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWait(state: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, event: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent?): EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, HistoryId>? = when {
        event is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.Lost -> TransitionsPart0.transitionWaitAt0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:123 :: _machine
    override fun onEntry(state: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, isDefaultEntry: Boolean) {
        when (state) {
            is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait -> onEntryOfWait()
        }
    }


    private fun onEntryOfWait() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:125 :: wait :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_1")
                return@send true
            }
            toParent("helloB", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:123 :: _machine
    override fun onExit(state: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState) {
        when (state) {
            is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait -> onExitOfWait()
        }
    }


    private fun onExitOfWait() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:125 :: wait :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:123 :: _machine
    override fun executeTransitionContent(source: ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState, transitionIndex: Int) {
        when (source) {
            is ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubState.Wait -> transitionContentOfWait(transitionIndex)
        }
    }


    // The content of `wait`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfWait(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfWaitAt0()
            else -> {}
        }
    }


    private fun transitionContentOfWaitAt0() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:129 :: wait :: _transition_0


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_0")
                return@send true
            }
            toParent("siblingReached", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }
}
