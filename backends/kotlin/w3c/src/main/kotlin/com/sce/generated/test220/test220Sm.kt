// SCE-GENERATED — DO NOT EDIT
// source-hash: 54883f10d588d3080c6344af54926ea3c2a8730d983f1c52ae1bc83cae5b341c
// source: test220.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/220/test220.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test220.scxml:5 :: _machine

package com.sce.generated.test220

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test220State : State {
    data object Fail : Test220State
    data object Pass : Test220State
    data object S0 : Test220State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test220Event : Event {
    data object Wildcard : Test220Event
    sealed interface Done : Test220Event {
        data object Invoke : Done
    }
    sealed interface Error : Test220Event {
        data object Execution : Error
    }
    data object Timeout : Test220Event
}
// --- State Machine (W3C SCXML) ---

class Test220StateMachine(
) : StateMachineEngine<Test220State, Test220Event>() {

    override val initialState: Test220State = Test220State.S0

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
    override fun isFinalState(state: Test220State): Boolean = when (state) {
        is Test220State.Fail -> true
        is Test220State.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test220State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test220State, HistoryId>> =
            listOf(StateTarget(Test220State.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<Test220State, HistoryId>(
            Test220State.S0,
            listOf(StateTarget(Test220State.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<Test220State, HistoryId>(
            Test220State.S0,
            listOf(StateTarget(Test220State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test220State? = when (stateId) {
        "fail" -> Test220State.Fail
        "pass" -> Test220State.Pass
        "s0" -> Test220State.S0
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test220State): String = when (state) {
        is Test220State.Fail -> "fail"
        is Test220State.Pass -> "pass"
        is Test220State.S0 -> "s0"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test220State): Int = when (state) {
        is Test220State.Fail -> 2
        is Test220State.Pass -> 1
        is Test220State.S0 -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test220Event? = when (name) {
        "done.invoke" -> Test220Event.Done.Invoke
        "error.execution" -> Test220Event.Error.Execution
        "timeout" -> Test220Event.Timeout
        "*" -> Test220Event.Wildcard
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test220Event): String? = when (event) {
        is Test220Event.Done.Invoke -> "done.invoke"
        is Test220Event.Error.Execution -> "error.execution"
        is Test220Event.Timeout -> "timeout"
        is Test220Event.Wildcard -> "*"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test220State, event: Test220Event?): EnabledTransition<Test220State, HistoryId>? = when (state) {
        is Test220State.S0 -> firstEnabledTransitionOfS0(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: Test220State, event: Test220Event?): EnabledTransition<Test220State, HistoryId>? = when {
        event is Test220Event.Done.Invoke -> TransitionsPart0.transitionS0At0
        event != null -> TransitionsPart0.transitionS0At1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test220.scxml:5 :: _machine
    override fun onEntry(state: Test220State, isDefaultEntry: Boolean) {
        when (state) {
            is Test220State.Fail -> onEntryOfFail()
            is Test220State.Pass -> onEntryOfPass()
            is Test220State.S0 -> onEntryOfS0()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: test220.scxml:23 :: fail :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: test220.scxml:22 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: test220.scxml:7 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(5000000L), Test220Event.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("_invoke_0", Test220State.S0)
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
    private fun deferStaticInvoke(invokeId: String, state: Test220State) {
        when (invokeId) {
            "_invoke_0" -> startInvokeOfS0At0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfS0At0(state: Test220State) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "s0.${nextInvokeStart("_invoke_0")}._invoke_0"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(Test220SceSynthInvokeInvoke0StateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("_invoke_0", childSM, false, Test220Event.Done.Invoke, "", generatedInvokeId, "", "test220__sce_synth_invoke__invoke_0", "_invoke_0")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test220.scxml:5 :: _machine
    override fun onExit(state: Test220State) {
        when (state) {
            is Test220State.Fail -> onExitOfFail()
            is Test220State.Pass -> onExitOfPass()
            is Test220State.S0 -> onExitOfS0()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: test220.scxml:23 :: fail :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: test220.scxml:22 :: pass :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: test220.scxml:7 :: s0 :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(Test220State.S0)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("_invoke_0")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test220.scxml:5 :: _machine
    override fun executeTransitionContent(source: Test220State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
