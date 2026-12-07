// SCE-GENERATED — DO NOT EDIT
// source-hash: d282ccac42b2f3523ee663134d8f00942ace78ac7a5f6ee08960376bb2340515
// source: test237.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/237/test237.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test237.scxml:8 :: _machine

package com.sce.generated.test237

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test237State : State {
    data object Fail : Test237State
    data object Pass : Test237State
    data object S0 : Test237State
    data object S1 : Test237State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test237Event : Event {
    data object Wildcard : Test237Event
    sealed interface Done : Test237Event {
        data object Invoke : Done
    }
    sealed interface Error : Test237Event {
        data object Execution : Error
    }
    data object Timeout1 : Test237Event
    data object Timeout2 : Test237Event
}
// --- State Machine (W3C SCXML) ---

class Test237StateMachine(
) : StateMachineEngine<Test237State, Test237Event>() {

    override val initialState: Test237State = Test237State.S0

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
    override fun isFinalState(state: Test237State): Boolean = when (state) {
        is Test237State.Fail -> true
        is Test237State.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test237State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test237State, HistoryId>> =
            listOf(StateTarget(Test237State.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<Test237State, HistoryId>(
            Test237State.S0,
            listOf(StateTarget(Test237State.S1)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 0, as the microstep reads it.
        val transitionS1At0 = EnabledTransition<Test237State, HistoryId>(
            Test237State.S1,
            listOf(StateTarget(Test237State.Fail)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 1, as the microstep reads it.
        val transitionS1At1 = EnabledTransition<Test237State, HistoryId>(
            Test237State.S1,
            listOf(StateTarget(Test237State.Pass)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test237State? = when (stateId) {
        "fail" -> Test237State.Fail
        "pass" -> Test237State.Pass
        "s0" -> Test237State.S0
        "s1" -> Test237State.S1
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test237State): String = when (state) {
        is Test237State.Fail -> "fail"
        is Test237State.Pass -> "pass"
        is Test237State.S0 -> "s0"
        is Test237State.S1 -> "s1"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test237State): Int = when (state) {
        is Test237State.Fail -> 3
        is Test237State.Pass -> 2
        is Test237State.S0 -> 0
        is Test237State.S1 -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test237Event? = when (name) {
        "done.invoke" -> Test237Event.Done.Invoke
        "error.execution" -> Test237Event.Error.Execution
        "timeout1" -> Test237Event.Timeout1
        "timeout2" -> Test237Event.Timeout2
        "*" -> Test237Event.Wildcard
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test237Event): String? = when (event) {
        is Test237Event.Done.Invoke -> "done.invoke"
        is Test237Event.Error.Execution -> "error.execution"
        is Test237Event.Timeout1 -> "timeout1"
        is Test237Event.Timeout2 -> "timeout2"
        is Test237Event.Wildcard -> "*"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test237State, event: Test237Event?): EnabledTransition<Test237State, HistoryId>? = when (state) {
        is Test237State.S0 -> firstEnabledTransitionOfS0(state, event)
        is Test237State.S1 -> firstEnabledTransitionOfS1(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: Test237State, event: Test237Event?): EnabledTransition<Test237State, HistoryId>? = when {
        event is Test237Event.Timeout1 -> TransitionsPart0.transitionS0At0
        else -> null
    }


    // s1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS1(state: Test237State, event: Test237Event?): EnabledTransition<Test237State, HistoryId>? = when {
        event is Test237Event.Done.Invoke -> TransitionsPart0.transitionS1At0
        event != null -> TransitionsPart0.transitionS1At1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test237.scxml:8 :: _machine
    override fun onEntry(state: Test237State, isDefaultEntry: Boolean) {
        when (state) {
            is Test237State.Fail -> onEntryOfFail()
            is Test237State.Pass -> onEntryOfPass()
            is Test237State.S0 -> onEntryOfS0()
            is Test237State.S1 -> onEntryOfS1()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: test237.scxml:44 :: fail :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: test237.scxml:43 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: test237.scxml:11 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(1000000L), Test237Event.Timeout1, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("_invoke_0", Test237State.S0)
    }

    private fun onEntryOfS1() {
                // SCE-MAP: test237.scxml:34 :: s1 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_1", com.sce.runtime.SendHelper.delayTicksMs(1500000L), Test237Event.Timeout2, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    // W3C SCXML 6.4: defer the start of the child session of the
    // `<invoke type="scxml">` (a static child, or a hybrid one that names its
    // child by `srcexpr`) `invokeId`, held by `state`, to the macrostep's
    // end. One body for the two things that start a child: entering the state
    // (`onEntry` above) and a restore, which starts again each running
    // invocation a saved state lists (`restartInvoke`). The child is not saved,
    // so what a restore needs is exactly what entering the state does, and two
    // spellings of it would be two places a change to one is forgotten in the
    // other. A state that exits before the macrostep ends cancels the entry
    // (`cancelPendingInvokesForState`) in either case.
    //
    // Each invoke's start is a method of its own (`startInvokeOf<State>At<n>`,
    // `n` its place among its state's invokes), and this dispatches to it with
    // one call an arm, for the reason `onEntry` does.
    private fun deferStaticInvoke(invokeId: String, state: Test237State) {
        when (invokeId) {
            "_invoke_0" -> startInvokeOfS0At0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfS0At0(state: Test237State) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "s0.${nextInvokeStart("_invoke_0")}._invoke_0"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(Test237SceSynthInvokeInvoke0StateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("_invoke_0", childSM, false, Test237Event.Done.Invoke, "", generatedInvokeId, "", "test237__sce_synth_invoke__invoke_0", "_invoke_0")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test237.scxml:8 :: _machine
    override fun onExit(state: Test237State) {
        when (state) {
            is Test237State.Fail -> onExitOfFail()
            is Test237State.Pass -> onExitOfPass()
            is Test237State.S0 -> onExitOfS0()
            is Test237State.S1 -> onExitOfS1()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: test237.scxml:44 :: fail :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: test237.scxml:43 :: pass :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: test237.scxml:11 :: s0 :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(Test237State.S0)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("_invoke_0")
    }

    private fun onExitOfS1() {
                // SCE-MAP: test237.scxml:34 :: s1 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test237.scxml:8 :: _machine
    override fun executeTransitionContent(source: Test237State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
