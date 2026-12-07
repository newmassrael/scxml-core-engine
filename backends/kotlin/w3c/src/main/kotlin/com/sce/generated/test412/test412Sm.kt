// SCE-GENERATED — DO NOT EDIT
// source-hash: a3f702ba9ab95441e430a842479a2d58f37c47908d57a0b24b814c94cda2cc91
// source: test412.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/412/test412.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test412.scxml:6 :: _machine

package com.sce.generated.test412

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test412State : State {
    data object Fail : Test412State
    data object Pass : Test412State
    data object S0 : Test412State
    data object S01 : Test412State
    data object S011 : Test412State
    data object S02 : Test412State
    data object S03 : Test412State
    data object S04 : Test412State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test412Event : Event {
    data object Wildcard : Test412Event
    sealed interface Error : Test412Event {
        data object Execution : Error
    }
    data object Event1 : Test412Event
    data object Event2 : Test412Event
    data object Event3 : Test412Event
    data object Timeout : Test412Event
}
// --- State Machine (W3C SCXML) ---

class Test412StateMachine(
) : StateMachineEngine<Test412State, Test412Event>() {

    override val initialState: Test412State = Test412State.S011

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

    // W3C SCXML 3.3: State hierarchy parent mapping
    override fun parentOf(state: Test412State): Test412State? = when (state) {
        is Test412State.S01 -> Test412State.S0
        is Test412State.S011 -> Test412State.S01
        is Test412State.S02 -> Test412State.S0
        is Test412State.S03 -> Test412State.S0
        is Test412State.S04 -> Test412State.S0
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: Test412State): Boolean = when (state) {
        is Test412State.S0 -> true
        is Test412State.S01 -> true
        else -> false
    }


    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: Test412State): Boolean = when (state) {
        is Test412State.Fail -> true
        is Test412State.Pass -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: Test412State): List<Test412State> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: Test412State): List<EntryTarget<Test412State, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test412State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val childStates: Map<Test412State, List<Test412State>> = LinkedHashMap<Test412State, List<Test412State>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<Test412State, List<Test412State>>) {
            table[Test412State.S0] = listOf(Test412State.S01, Test412State.S02, Test412State.S03, Test412State.S04)
            table[Test412State.S01] = listOf(Test412State.S011)
        }


        val initialTargets: Map<Test412State, List<EntryTarget<Test412State, HistoryId>>> = LinkedHashMap<Test412State, List<EntryTarget<Test412State, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<Test412State, List<EntryTarget<Test412State, HistoryId>>>) {
            table[Test412State.S0] = listOf(StateTarget(Test412State.S01))
            table[Test412State.S01] = listOf(StateTarget(Test412State.S011))
        }


        val documentInitialTargetList: List<EntryTarget<Test412State, HistoryId>> =
            listOf(StateTarget(Test412State.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S0,
            listOf(StateTarget(Test412State.Fail)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S0,
            listOf(StateTarget(Test412State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 2, as the microstep reads it.
        val transitionS0At2 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S0,
            listOf(StateTarget(Test412State.Pass)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s011's transition 0, as the microstep reads it.
        val transitionS011At0 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S011,
            listOf(StateTarget(Test412State.S02)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s02's transition 0, as the microstep reads it.
        val transitionS02At0 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S02,
            listOf(StateTarget(Test412State.S03)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s02's transition 1, as the microstep reads it.
        val transitionS02At1 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S02,
            listOf(StateTarget(Test412State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s03's transition 0, as the microstep reads it.
        val transitionS03At0 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S03,
            listOf(StateTarget(Test412State.S04)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s03's transition 1, as the microstep reads it.
        val transitionS03At1 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S03,
            listOf(StateTarget(Test412State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s04's transition 0, as the microstep reads it.
        val transitionS04At0 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S04,
            listOf(StateTarget(Test412State.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s04's transition 1, as the microstep reads it.
        val transitionS04At1 = EnabledTransition<Test412State, HistoryId>(
            Test412State.S04,
            listOf(StateTarget(Test412State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test412State? = when (stateId) {
        "fail" -> Test412State.Fail
        "pass" -> Test412State.Pass
        "s0" -> Test412State.S0
        "s01" -> Test412State.S01
        "s011" -> Test412State.S011
        "s02" -> Test412State.S02
        "s03" -> Test412State.S03
        "s04" -> Test412State.S04
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test412State): String = when (state) {
        is Test412State.Fail -> "fail"
        is Test412State.Pass -> "pass"
        is Test412State.S0 -> "s0"
        is Test412State.S01 -> "s01"
        is Test412State.S011 -> "s011"
        is Test412State.S02 -> "s02"
        is Test412State.S03 -> "s03"
        is Test412State.S04 -> "s04"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test412State): Int = when (state) {
        is Test412State.Fail -> 7
        is Test412State.Pass -> 6
        is Test412State.S0 -> 0
        is Test412State.S01 -> 1
        is Test412State.S011 -> 2
        is Test412State.S02 -> 3
        is Test412State.S03 -> 4
        is Test412State.S04 -> 5
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test412Event? = when (name) {
        "error.execution" -> Test412Event.Error.Execution
        "event1" -> Test412Event.Event1
        "event2" -> Test412Event.Event2
        "event3" -> Test412Event.Event3
        "timeout" -> Test412Event.Timeout
        "*" -> Test412Event.Wildcard
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test412Event): String? = when (event) {
        is Test412Event.Error.Execution -> "error.execution"
        is Test412Event.Event1 -> "event1"
        is Test412Event.Event2 -> "event2"
        is Test412Event.Event3 -> "event3"
        is Test412Event.Timeout -> "timeout"
        is Test412Event.Wildcard -> "*"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test412State, event: Test412Event?): EnabledTransition<Test412State, HistoryId>? = when (state) {
        is Test412State.S0 -> firstEnabledTransitionOfS0(state, event)
        is Test412State.S011 -> firstEnabledTransitionOfS011(state, event)
        is Test412State.S02 -> firstEnabledTransitionOfS02(state, event)
        is Test412State.S03 -> firstEnabledTransitionOfS03(state, event)
        is Test412State.S04 -> firstEnabledTransitionOfS04(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: Test412State, event: Test412Event?): EnabledTransition<Test412State, HistoryId>? = when {
        event is Test412Event.Timeout -> TransitionsPart0.transitionS0At0
        event is Test412Event.Event1 -> TransitionsPart0.transitionS0At1
        event is Test412Event.Event2 -> TransitionsPart0.transitionS0At2
        else -> null
    }


    // s011's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS011(state: Test412State, event: Test412Event?): EnabledTransition<Test412State, HistoryId>? = when {
        event == null -> TransitionsPart0.transitionS011At0
        else -> null
    }


    // s02's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS02(state: Test412State, event: Test412Event?): EnabledTransition<Test412State, HistoryId>? = when {
        event is Test412Event.Event1 -> TransitionsPart0.transitionS02At0
        event != null -> TransitionsPart0.transitionS02At1
        else -> null
    }


    // s03's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS03(state: Test412State, event: Test412Event?): EnabledTransition<Test412State, HistoryId>? = when {
        event is Test412Event.Event2 -> TransitionsPart0.transitionS03At0
        event != null -> TransitionsPart0.transitionS03At1
        else -> null
    }


    // s04's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS04(state: Test412State, event: Test412Event?): EnabledTransition<Test412State, HistoryId>? = when {
        event is Test412Event.Event3 -> TransitionsPart0.transitionS04At0
        event != null -> TransitionsPart0.transitionS04At1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test412.scxml:6 :: _machine
    override fun onEntry(state: Test412State, isDefaultEntry: Boolean) {
        when (state) {
            is Test412State.Fail -> onEntryOfFail()
            is Test412State.Pass -> onEntryOfPass()
            is Test412State.S0 -> onEntryOfS0()
            is Test412State.S01 -> onEntryOfS01(isDefaultEntry)
            is Test412State.S011 -> onEntryOfS011()
            is Test412State.S02 -> onEntryOfS02()
            is Test412State.S03 -> onEntryOfS03()
            is Test412State.S04 -> onEntryOfS04()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: test412.scxml:54 :: fail :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: test412.scxml:53 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: test412.scxml:9 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(1000000L), Test412Event.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfS01(isDefaultEntry: Boolean) {
                // SCE-MAP: test412.scxml:18 :: s01 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            raiseInternal(Test412Event.Event1)
                }
                // W3C SCXML 3.3.2: the <initial> transition's content runs when,
                // and only when, this state's initial state is entered by
                // default — not when the state is entered only as the ancestor
                // of a deeper target.
                if (isDefaultEntry) {
                    // W3C SCXML 4.9: its own block, ended by `return@run`.
                    run {

            raiseInternal(Test412Event.Event2)
                    }
                }
    }

    private fun onEntryOfS011() {
                // SCE-MAP: test412.scxml:28 :: s011 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            raiseInternal(Test412Event.Event3)
                }
    }

    private fun onEntryOfS02() {
                // SCE-MAP: test412.scxml:36 :: s02 :: _state_body
    }

    private fun onEntryOfS03() {
                // SCE-MAP: test412.scxml:41 :: s03 :: _state_body
    }

    private fun onEntryOfS04() {
                // SCE-MAP: test412.scxml:46 :: s04 :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test412.scxml:6 :: _machine
    override fun onExit(state: Test412State) {
        when (state) {
            is Test412State.Fail -> onExitOfFail()
            is Test412State.Pass -> onExitOfPass()
            is Test412State.S0 -> onExitOfS0()
            is Test412State.S01 -> onExitOfS01()
            is Test412State.S011 -> onExitOfS011()
            is Test412State.S02 -> onExitOfS02()
            is Test412State.S03 -> onExitOfS03()
            is Test412State.S04 -> onExitOfS04()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: test412.scxml:54 :: fail :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: test412.scxml:53 :: pass :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: test412.scxml:9 :: s0 :: _state_body
    }

    private fun onExitOfS01() {
                // SCE-MAP: test412.scxml:18 :: s01 :: _state_body
    }

    private fun onExitOfS011() {
                // SCE-MAP: test412.scxml:28 :: s011 :: _state_body
    }

    private fun onExitOfS02() {
                // SCE-MAP: test412.scxml:36 :: s02 :: _state_body
    }

    private fun onExitOfS03() {
                // SCE-MAP: test412.scxml:41 :: s03 :: _state_body
    }

    private fun onExitOfS04() {
                // SCE-MAP: test412.scxml:46 :: s04 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test412.scxml:6 :: _machine
    override fun executeTransitionContent(source: Test412State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
