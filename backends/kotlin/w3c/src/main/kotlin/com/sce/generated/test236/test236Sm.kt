// SCE-GENERATED — DO NOT EDIT
// source-hash: 5a095d22970297c11305d0511d6a4144b57baee226525a5af9b1a3c5e44b7d3e
// source: test236.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/236/test236.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test236.scxml:7 :: _machine

package com.sce.generated.test236

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test236State : State {
    data object Fail : Test236State
    data object Pass : Test236State
    data object S0 : Test236State
    data object S1 : Test236State
    data object S2 : Test236State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test236Event : Event {
    data object Wildcard : Test236Event
    data object ChildToParent : Test236Event
    sealed interface Done : Test236Event {
        data object Invoke : Done
    }
    sealed interface Error : Test236Event {
        data object Execution : Error
    }
    data object Timeout : Test236Event
}
// --- State Machine (W3C SCXML) ---

class Test236StateMachine(
) : StateMachineEngine<Test236State, Test236Event>() {

    override val initialState: Test236State = Test236State.S0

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
    override fun isFinalState(state: Test236State): Boolean = when (state) {
        is Test236State.Fail -> true
        is Test236State.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test236State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test236State, HistoryId>> =
            listOf(StateTarget(Test236State.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<Test236State, HistoryId>(
            Test236State.S0,
            listOf(StateTarget(Test236State.S1)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<Test236State, HistoryId>(
            Test236State.S0,
            listOf(StateTarget(Test236State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 0, as the microstep reads it.
        val transitionS1At0 = EnabledTransition<Test236State, HistoryId>(
            Test236State.S1,
            listOf(StateTarget(Test236State.S2)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 1, as the microstep reads it.
        val transitionS1At1 = EnabledTransition<Test236State, HistoryId>(
            Test236State.S1,
            listOf(StateTarget(Test236State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s2's transition 0, as the microstep reads it.
        val transitionS2At0 = EnabledTransition<Test236State, HistoryId>(
            Test236State.S2,
            listOf(StateTarget(Test236State.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s2's transition 1, as the microstep reads it.
        val transitionS2At1 = EnabledTransition<Test236State, HistoryId>(
            Test236State.S2,
            listOf(StateTarget(Test236State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test236State? = when (stateId) {
        "fail" -> Test236State.Fail
        "pass" -> Test236State.Pass
        "s0" -> Test236State.S0
        "s1" -> Test236State.S1
        "s2" -> Test236State.S2
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test236State): String = when (state) {
        is Test236State.Fail -> "fail"
        is Test236State.Pass -> "pass"
        is Test236State.S0 -> "s0"
        is Test236State.S1 -> "s1"
        is Test236State.S2 -> "s2"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test236State): Int = when (state) {
        is Test236State.Fail -> 4
        is Test236State.Pass -> 3
        is Test236State.S0 -> 0
        is Test236State.S1 -> 1
        is Test236State.S2 -> 2
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test236Event? = when (name) {
        "childToParent" -> Test236Event.ChildToParent
        "done.invoke" -> Test236Event.Done.Invoke
        "error.execution" -> Test236Event.Error.Execution
        "timeout" -> Test236Event.Timeout
        "*" -> Test236Event.Wildcard
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test236Event): String? = when (event) {
        is Test236Event.ChildToParent -> "childToParent"
        is Test236Event.Done.Invoke -> "done.invoke"
        is Test236Event.Error.Execution -> "error.execution"
        is Test236Event.Timeout -> "timeout"
        is Test236Event.Wildcard -> "*"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test236State, event: Test236Event?): EnabledTransition<Test236State, HistoryId>? = when (state) {
        is Test236State.S0 -> firstEnabledTransitionOfS0(state, event)
        is Test236State.S1 -> firstEnabledTransitionOfS1(state, event)
        is Test236State.S2 -> firstEnabledTransitionOfS2(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: Test236State, event: Test236Event?): EnabledTransition<Test236State, HistoryId>? = when {
        event is Test236Event.ChildToParent -> TransitionsPart0.transitionS0At0
        event is Test236Event.Done.Invoke -> TransitionsPart0.transitionS0At1
        else -> null
    }


    // s1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS1(state: Test236State, event: Test236Event?): EnabledTransition<Test236State, HistoryId>? = when {
        event is Test236Event.Done.Invoke -> TransitionsPart0.transitionS1At0
        event != null -> TransitionsPart0.transitionS1At1
        else -> null
    }


    // s2's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS2(state: Test236State, event: Test236Event?): EnabledTransition<Test236State, HistoryId>? = when {
        event is Test236Event.Timeout -> TransitionsPart0.transitionS2At0
        event != null -> TransitionsPart0.transitionS2At1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test236.scxml:7 :: _machine
    override fun onEntry(state: Test236State, isDefaultEntry: Boolean) {
        when (state) {
            is Test236State.Fail -> onEntryOfFail()
            is Test236State.Pass -> onEntryOfPass()
            is Test236State.S0 -> onEntryOfS0()
            is Test236State.S1 -> onEntryOfS1()
            is Test236State.S2 -> onEntryOfS2()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: test236.scxml:42 :: fail :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: test236.scxml:41 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: test236.scxml:10 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(2000000L), Test236Event.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("_invoke_0", Test236State.S0)
    }

    private fun onEntryOfS1() {
                // SCE-MAP: test236.scxml:30 :: s1 :: _state_body
    }

    private fun onEntryOfS2() {
                // SCE-MAP: test236.scxml:36 :: s2 :: _state_body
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
    private fun deferStaticInvoke(invokeId: String, state: Test236State) {
        when (invokeId) {
            "_invoke_0" -> startInvokeOfS0At0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfS0At0(state: Test236State) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "s0.${nextInvokeStart("_invoke_0")}._invoke_0"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(Test236SceSynthInvokeInvoke0StateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("_invoke_0", childSM, false, Test236Event.Done.Invoke, "", generatedInvokeId, "", "test236__sce_synth_invoke__invoke_0", "_invoke_0")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test236.scxml:7 :: _machine
    override fun onExit(state: Test236State) {
        when (state) {
            is Test236State.Fail -> onExitOfFail()
            is Test236State.Pass -> onExitOfPass()
            is Test236State.S0 -> onExitOfS0()
            is Test236State.S1 -> onExitOfS1()
            is Test236State.S2 -> onExitOfS2()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: test236.scxml:42 :: fail :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: test236.scxml:41 :: pass :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: test236.scxml:10 :: s0 :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(Test236State.S0)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("_invoke_0")
    }

    private fun onExitOfS1() {
                // SCE-MAP: test236.scxml:30 :: s1 :: _state_body
    }

    private fun onExitOfS2() {
                // SCE-MAP: test236.scxml:36 :: s2 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test236.scxml:7 :: _machine
    override fun executeTransitionContent(source: Test236State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
