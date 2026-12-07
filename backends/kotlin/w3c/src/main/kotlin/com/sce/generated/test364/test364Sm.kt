// SCE-GENERATED — DO NOT EDIT
// source-hash: d98f92a9ebb4d5eb0b576e3f497c51fcc5bb5aba836b22b415a9718b982c61a7
// source: test364.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/364/test364.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test364.scxml:7 :: _machine

package com.sce.generated.test364

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test364State : State {
    data object Fail : Test364State
    data object Pass : Test364State
    data object S1 : Test364State
    data object S11 : Test364State
    data object S111 : Test364State
    data object S11p1 : Test364State
    data object S11p11 : Test364State
    data object S11p111 : Test364State
    data object S11p112 : Test364State
    data object S11p12 : Test364State
    data object S11p121 : Test364State
    data object S11p122 : Test364State
    data object S2 : Test364State
    data object S21 : Test364State
    data object S211 : Test364State
    data object S21p1 : Test364State
    data object S21p11 : Test364State
    data object S21p111 : Test364State
    data object S21p112 : Test364State
    data object S21p12 : Test364State
    data object S21p121 : Test364State
    data object S21p122 : Test364State
    data object S3 : Test364State
    data object S31 : Test364State
    data object S311 : Test364State
    data object S3111 : Test364State
    data object S3112 : Test364State
    data object S312 : Test364State
    data object S32 : Test364State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test364Event : Event {
    data object InS11p112 : Test364Event
    data object InS21p112 : Test364Event
    sealed interface Error : Test364Event {
        data object Execution : Error
    }
    data object Timeout : Test364Event
}
// --- State Machine (W3C SCXML) ---

class Test364StateMachine(
) : StateMachineEngine<Test364State, Test364Event>() {

    override val initialState: Test364State = Test364State.S1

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
    override fun parentOf(state: Test364State): Test364State? = when (state) {
        is Test364State.S11 -> Test364State.S1
        is Test364State.S111 -> Test364State.S11
        is Test364State.S11p1 -> Test364State.S11
        is Test364State.S11p11 -> Test364State.S11p1
        is Test364State.S11p111 -> Test364State.S11p11
        is Test364State.S11p112 -> Test364State.S11p11
        is Test364State.S11p12 -> Test364State.S11p1
        is Test364State.S11p121 -> Test364State.S11p12
        is Test364State.S11p122 -> Test364State.S11p12
        is Test364State.S21 -> Test364State.S2
        is Test364State.S211 -> Test364State.S21
        is Test364State.S21p1 -> Test364State.S21
        is Test364State.S21p11 -> Test364State.S21p1
        is Test364State.S21p111 -> Test364State.S21p11
        is Test364State.S21p112 -> Test364State.S21p11
        is Test364State.S21p12 -> Test364State.S21p1
        is Test364State.S21p121 -> Test364State.S21p12
        is Test364State.S21p122 -> Test364State.S21p12
        is Test364State.S31 -> Test364State.S3
        is Test364State.S311 -> Test364State.S31
        is Test364State.S3111 -> Test364State.S311
        is Test364State.S3112 -> Test364State.S311
        is Test364State.S312 -> Test364State.S311
        is Test364State.S32 -> Test364State.S311
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: Test364State): Boolean = when (state) {
        is Test364State.S1 -> true
        is Test364State.S11 -> true
        is Test364State.S11p11 -> true
        is Test364State.S11p12 -> true
        is Test364State.S2 -> true
        is Test364State.S21 -> true
        is Test364State.S21p11 -> true
        is Test364State.S21p12 -> true
        is Test364State.S3 -> true
        is Test364State.S31 -> true
        is Test364State.S311 -> true
        else -> false
    }


    // W3C SCXML 3.4: Check if state is a parallel state
    override fun isParallelState(state: Test364State): Boolean = when (state) {
        is Test364State.S11p1 -> true
        is Test364State.S21p1 -> true
        else -> false
    }


    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: Test364State): Boolean = when (state) {
        is Test364State.Fail -> true
        is Test364State.Pass -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: Test364State): List<Test364State> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: Test364State): List<EntryTarget<Test364State, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test364State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val childStates: Map<Test364State, List<Test364State>> = LinkedHashMap<Test364State, List<Test364State>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<Test364State, List<Test364State>>) {
            table[Test364State.S1] = listOf(Test364State.S11)
            table[Test364State.S11] = listOf(Test364State.S111, Test364State.S11p1)
            table[Test364State.S11p1] = listOf(Test364State.S11p11, Test364State.S11p12)
            table[Test364State.S11p11] = listOf(Test364State.S11p111, Test364State.S11p112)
            table[Test364State.S11p12] = listOf(Test364State.S11p121, Test364State.S11p122)
            table[Test364State.S2] = listOf(Test364State.S21)
            table[Test364State.S21] = listOf(Test364State.S211, Test364State.S21p1)
            table[Test364State.S21p1] = listOf(Test364State.S21p11, Test364State.S21p12)
            table[Test364State.S21p11] = listOf(Test364State.S21p111, Test364State.S21p112)
            table[Test364State.S21p12] = listOf(Test364State.S21p121, Test364State.S21p122)
            table[Test364State.S3] = listOf(Test364State.S31)
            table[Test364State.S31] = listOf(Test364State.S311)
            table[Test364State.S311] = listOf(Test364State.S3111, Test364State.S3112, Test364State.S312, Test364State.S32)
        }


        val initialTargets: Map<Test364State, List<EntryTarget<Test364State, HistoryId>>> = LinkedHashMap<Test364State, List<EntryTarget<Test364State, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<Test364State, List<EntryTarget<Test364State, HistoryId>>>) {
            table[Test364State.S1] = listOf(StateTarget(Test364State.S11p112), StateTarget(Test364State.S11p122))
            table[Test364State.S11] = listOf(StateTarget(Test364State.S111))
            table[Test364State.S11p11] = listOf(StateTarget(Test364State.S11p111))
            table[Test364State.S11p12] = listOf(StateTarget(Test364State.S11p121))
            table[Test364State.S2] = listOf(StateTarget(Test364State.S21p112), StateTarget(Test364State.S21p122))
            table[Test364State.S21] = listOf(StateTarget(Test364State.S211))
            table[Test364State.S21p11] = listOf(StateTarget(Test364State.S21p111))
            table[Test364State.S21p12] = listOf(StateTarget(Test364State.S21p121))
            table[Test364State.S3] = listOf(StateTarget(Test364State.S31))
            table[Test364State.S31] = listOf(StateTarget(Test364State.S311))
            table[Test364State.S311] = listOf(StateTarget(Test364State.S3111))
        }


        val documentInitialTargetList: List<EntryTarget<Test364State, HistoryId>> =
            listOf(StateTarget(Test364State.S1))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s1's transition 0, as the microstep reads it.
        val transitionS1At0 = EnabledTransition<Test364State, HistoryId>(
            Test364State.S1,
            listOf(StateTarget(Test364State.Fail)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s11p122's transition 0, as the microstep reads it.
        val transitionS11p122At0 = EnabledTransition<Test364State, HistoryId>(
            Test364State.S11p122,
            listOf(StateTarget(Test364State.S2)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s2's transition 0, as the microstep reads it.
        val transitionS2At0 = EnabledTransition<Test364State, HistoryId>(
            Test364State.S2,
            listOf(StateTarget(Test364State.Fail)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s21p122's transition 0, as the microstep reads it.
        val transitionS21p122At0 = EnabledTransition<Test364State, HistoryId>(
            Test364State.S21p122,
            listOf(StateTarget(Test364State.S3)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s3's transition 0, as the microstep reads it.
        val transitionS3At0 = EnabledTransition<Test364State, HistoryId>(
            Test364State.S3,
            listOf(StateTarget(Test364State.Fail)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s3111's transition 0, as the microstep reads it.
        val transitionS3111At0 = EnabledTransition<Test364State, HistoryId>(
            Test364State.S3111,
            listOf(StateTarget(Test364State.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test364State? = when (stateId) {
        "fail" -> Test364State.Fail
        "pass" -> Test364State.Pass
        "s1" -> Test364State.S1
        "s11" -> Test364State.S11
        "s111" -> Test364State.S111
        "s11p1" -> Test364State.S11p1
        "s11p11" -> Test364State.S11p11
        "s11p111" -> Test364State.S11p111
        "s11p112" -> Test364State.S11p112
        "s11p12" -> Test364State.S11p12
        "s11p121" -> Test364State.S11p121
        "s11p122" -> Test364State.S11p122
        "s2" -> Test364State.S2
        "s21" -> Test364State.S21
        "s211" -> Test364State.S211
        "s21p1" -> Test364State.S21p1
        "s21p11" -> Test364State.S21p11
        "s21p111" -> Test364State.S21p111
        "s21p112" -> Test364State.S21p112
        "s21p12" -> Test364State.S21p12
        "s21p121" -> Test364State.S21p121
        "s21p122" -> Test364State.S21p122
        "s3" -> Test364State.S3
        "s31" -> Test364State.S31
        "s311" -> Test364State.S311
        "s3111" -> Test364State.S3111
        "s3112" -> Test364State.S3112
        "s312" -> Test364State.S312
        "s32" -> Test364State.S32
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test364State): String = when (state) {
        is Test364State.Fail -> "fail"
        is Test364State.Pass -> "pass"
        is Test364State.S1 -> "s1"
        is Test364State.S11 -> "s11"
        is Test364State.S111 -> "s111"
        is Test364State.S11p1 -> "s11p1"
        is Test364State.S11p11 -> "s11p11"
        is Test364State.S11p111 -> "s11p111"
        is Test364State.S11p112 -> "s11p112"
        is Test364State.S11p12 -> "s11p12"
        is Test364State.S11p121 -> "s11p121"
        is Test364State.S11p122 -> "s11p122"
        is Test364State.S2 -> "s2"
        is Test364State.S21 -> "s21"
        is Test364State.S211 -> "s211"
        is Test364State.S21p1 -> "s21p1"
        is Test364State.S21p11 -> "s21p11"
        is Test364State.S21p111 -> "s21p111"
        is Test364State.S21p112 -> "s21p112"
        is Test364State.S21p12 -> "s21p12"
        is Test364State.S21p121 -> "s21p121"
        is Test364State.S21p122 -> "s21p122"
        is Test364State.S3 -> "s3"
        is Test364State.S31 -> "s31"
        is Test364State.S311 -> "s311"
        is Test364State.S3111 -> "s3111"
        is Test364State.S3112 -> "s3112"
        is Test364State.S312 -> "s312"
        is Test364State.S32 -> "s32"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test364State): Int = when (state) {
        is Test364State.Fail -> 28
        is Test364State.Pass -> 27
        is Test364State.S1 -> 0
        is Test364State.S11 -> 1
        is Test364State.S111 -> 2
        is Test364State.S11p1 -> 3
        is Test364State.S11p11 -> 4
        is Test364State.S11p111 -> 5
        is Test364State.S11p112 -> 6
        is Test364State.S11p12 -> 7
        is Test364State.S11p121 -> 8
        is Test364State.S11p122 -> 9
        is Test364State.S2 -> 10
        is Test364State.S21 -> 11
        is Test364State.S211 -> 12
        is Test364State.S21p1 -> 13
        is Test364State.S21p11 -> 14
        is Test364State.S21p111 -> 15
        is Test364State.S21p112 -> 16
        is Test364State.S21p12 -> 17
        is Test364State.S21p121 -> 18
        is Test364State.S21p122 -> 19
        is Test364State.S3 -> 20
        is Test364State.S31 -> 21
        is Test364State.S311 -> 22
        is Test364State.S3111 -> 23
        is Test364State.S3112 -> 24
        is Test364State.S312 -> 25
        is Test364State.S32 -> 26
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test364Event? = when (name) {
        "error.execution" -> Test364Event.Error.Execution
        "In-s11p112" -> Test364Event.InS11p112
        "In-s21p112" -> Test364Event.InS21p112
        "timeout" -> Test364Event.Timeout
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test364Event): String? = when (event) {
        is Test364Event.Error.Execution -> "error.execution"
        is Test364Event.InS11p112 -> "In-s11p112"
        is Test364Event.InS21p112 -> "In-s21p112"
        is Test364Event.Timeout -> "timeout"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test364State, event: Test364Event?): EnabledTransition<Test364State, HistoryId>? = when (state) {
        is Test364State.S1 -> firstEnabledTransitionOfS1(state, event)
        is Test364State.S11p122 -> firstEnabledTransitionOfS11p122(state, event)
        is Test364State.S2 -> firstEnabledTransitionOfS2(state, event)
        is Test364State.S21p122 -> firstEnabledTransitionOfS21p122(state, event)
        is Test364State.S3 -> firstEnabledTransitionOfS3(state, event)
        is Test364State.S3111 -> firstEnabledTransitionOfS3111(state, event)
        else -> null
    }


    // s1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS1(state: Test364State, event: Test364Event?): EnabledTransition<Test364State, HistoryId>? = when {
        event is Test364Event.Timeout -> TransitionsPart0.transitionS1At0
        else -> null
    }


    // s11p122's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS11p122(state: Test364State, event: Test364Event?): EnabledTransition<Test364State, HistoryId>? = when {
        event is Test364Event.InS11p112 -> TransitionsPart0.transitionS11p122At0
        else -> null
    }


    // s2's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS2(state: Test364State, event: Test364Event?): EnabledTransition<Test364State, HistoryId>? = when {
        event is Test364Event.Timeout -> TransitionsPart0.transitionS2At0
        else -> null
    }


    // s21p122's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS21p122(state: Test364State, event: Test364Event?): EnabledTransition<Test364State, HistoryId>? = when {
        event is Test364Event.InS21p112 -> TransitionsPart0.transitionS21p122At0
        else -> null
    }


    // s3's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS3(state: Test364State, event: Test364Event?): EnabledTransition<Test364State, HistoryId>? = when {
        event == null -> TransitionsPart0.transitionS3At0
        else -> null
    }


    // s3111's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS3111(state: Test364State, event: Test364Event?): EnabledTransition<Test364State, HistoryId>? = when {
        event == null -> TransitionsPart0.transitionS3111At0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test364.scxml:7 :: _machine
    override fun onEntry(state: Test364State, isDefaultEntry: Boolean) {
        when (state) {
            is Test364State.Fail -> onEntryOfFail()
            is Test364State.Pass -> onEntryOfPass()
            is Test364State.S1 -> onEntryOfS1()
            is Test364State.S11 -> onEntryOfS11()
            is Test364State.S111 -> onEntryOfS111()
            is Test364State.S11p1 -> onEntryOfS11p1()
            is Test364State.S11p11 -> onEntryOfS11p11()
            is Test364State.S11p111 -> onEntryOfS11p111()
            is Test364State.S11p112 -> onEntryOfS11p112()
            is Test364State.S11p12 -> onEntryOfS11p12()
            is Test364State.S11p121 -> onEntryOfS11p121()
            is Test364State.S11p122 -> onEntryOfS11p122()
            is Test364State.S2 -> onEntryOfS2()
            is Test364State.S21 -> onEntryOfS21()
            is Test364State.S211 -> onEntryOfS211()
            is Test364State.S21p1 -> onEntryOfS21p1()
            is Test364State.S21p11 -> onEntryOfS21p11()
            is Test364State.S21p111 -> onEntryOfS21p111()
            is Test364State.S21p112 -> onEntryOfS21p112()
            is Test364State.S21p12 -> onEntryOfS21p12()
            is Test364State.S21p121 -> onEntryOfS21p121()
            is Test364State.S21p122 -> onEntryOfS21p122()
            is Test364State.S3 -> onEntryOfS3()
            is Test364State.S31 -> onEntryOfS31()
            is Test364State.S311 -> onEntryOfS311()
            is Test364State.S3111 -> onEntryOfS3111()
            is Test364State.S3112 -> onEntryOfS3112()
            is Test364State.S312 -> onEntryOfS312()
            is Test364State.S32 -> onEntryOfS32()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: test364.scxml:76 :: fail :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: test364.scxml:75 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS1() {
                // SCE-MAP: test364.scxml:9 :: s1 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(1000000L), Test364Event.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfS11() {
                // SCE-MAP: test364.scxml:14 :: s11 :: _state_body
    }

    private fun onEntryOfS111() {
                // SCE-MAP: test364.scxml:15 :: s111 :: _state_body
    }

    private fun onEntryOfS11p1() {
                // SCE-MAP: test364.scxml:16 :: s11p1 :: _state_body
    }

    private fun onEntryOfS11p11() {
                // SCE-MAP: test364.scxml:17 :: s11p11 :: _state_body
    }

    private fun onEntryOfS11p111() {
                // SCE-MAP: test364.scxml:18 :: s11p111 :: _state_body
    }

    private fun onEntryOfS11p112() {
                // SCE-MAP: test364.scxml:19 :: s11p112 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            raiseInternal(Test364Event.InS11p112)
                }
    }

    private fun onEntryOfS11p12() {
                // SCE-MAP: test364.scxml:25 :: s11p12 :: _state_body
    }

    private fun onEntryOfS11p121() {
                // SCE-MAP: test364.scxml:26 :: s11p121 :: _state_body
    }

    private fun onEntryOfS11p122() {
                // SCE-MAP: test364.scxml:27 :: s11p122 :: _state_body
    }

    private fun onEntryOfS2() {
                // SCE-MAP: test364.scxml:35 :: s2 :: _state_body
    }

    private fun onEntryOfS21() {
                // SCE-MAP: test364.scxml:40 :: s21 :: _state_body
    }

    private fun onEntryOfS211() {
                // SCE-MAP: test364.scxml:41 :: s211 :: _state_body
    }

    private fun onEntryOfS21p1() {
                // SCE-MAP: test364.scxml:42 :: s21p1 :: _state_body
    }

    private fun onEntryOfS21p11() {
                // SCE-MAP: test364.scxml:43 :: s21p11 :: _state_body
    }

    private fun onEntryOfS21p111() {
                // SCE-MAP: test364.scxml:44 :: s21p111 :: _state_body
    }

    private fun onEntryOfS21p112() {
                // SCE-MAP: test364.scxml:45 :: s21p112 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            raiseInternal(Test364Event.InS21p112)
                }
    }

    private fun onEntryOfS21p12() {
                // SCE-MAP: test364.scxml:51 :: s21p12 :: _state_body
    }

    private fun onEntryOfS21p121() {
                // SCE-MAP: test364.scxml:52 :: s21p121 :: _state_body
    }

    private fun onEntryOfS21p122() {
                // SCE-MAP: test364.scxml:53 :: s21p122 :: _state_body
    }

    private fun onEntryOfS3() {
                // SCE-MAP: test364.scxml:61 :: s3 :: _state_body
    }

    private fun onEntryOfS31() {
                // SCE-MAP: test364.scxml:63 :: s31 :: _state_body
    }

    private fun onEntryOfS311() {
                // SCE-MAP: test364.scxml:64 :: s311 :: _state_body
    }

    private fun onEntryOfS3111() {
                // SCE-MAP: test364.scxml:65 :: s3111 :: _state_body
    }

    private fun onEntryOfS3112() {
                // SCE-MAP: test364.scxml:68 :: s3112 :: _state_body
    }

    private fun onEntryOfS312() {
                // SCE-MAP: test364.scxml:69 :: s312 :: _state_body
    }

    private fun onEntryOfS32() {
                // SCE-MAP: test364.scxml:70 :: s32 :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test364.scxml:7 :: _machine
    override fun onExit(state: Test364State) {
        when (state) {
            is Test364State.Fail -> onExitOfFail()
            is Test364State.Pass -> onExitOfPass()
            is Test364State.S1 -> onExitOfS1()
            is Test364State.S11 -> onExitOfS11()
            is Test364State.S111 -> onExitOfS111()
            is Test364State.S11p1 -> onExitOfS11p1()
            is Test364State.S11p11 -> onExitOfS11p11()
            is Test364State.S11p111 -> onExitOfS11p111()
            is Test364State.S11p112 -> onExitOfS11p112()
            is Test364State.S11p12 -> onExitOfS11p12()
            is Test364State.S11p121 -> onExitOfS11p121()
            is Test364State.S11p122 -> onExitOfS11p122()
            is Test364State.S2 -> onExitOfS2()
            is Test364State.S21 -> onExitOfS21()
            is Test364State.S211 -> onExitOfS211()
            is Test364State.S21p1 -> onExitOfS21p1()
            is Test364State.S21p11 -> onExitOfS21p11()
            is Test364State.S21p111 -> onExitOfS21p111()
            is Test364State.S21p112 -> onExitOfS21p112()
            is Test364State.S21p12 -> onExitOfS21p12()
            is Test364State.S21p121 -> onExitOfS21p121()
            is Test364State.S21p122 -> onExitOfS21p122()
            is Test364State.S3 -> onExitOfS3()
            is Test364State.S31 -> onExitOfS31()
            is Test364State.S311 -> onExitOfS311()
            is Test364State.S3111 -> onExitOfS3111()
            is Test364State.S3112 -> onExitOfS3112()
            is Test364State.S312 -> onExitOfS312()
            is Test364State.S32 -> onExitOfS32()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: test364.scxml:76 :: fail :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: test364.scxml:75 :: pass :: _state_body
    }

    private fun onExitOfS1() {
                // SCE-MAP: test364.scxml:9 :: s1 :: _state_body
    }

    private fun onExitOfS11() {
                // SCE-MAP: test364.scxml:14 :: s11 :: _state_body
    }

    private fun onExitOfS111() {
                // SCE-MAP: test364.scxml:15 :: s111 :: _state_body
    }

    private fun onExitOfS11p1() {
                // SCE-MAP: test364.scxml:16 :: s11p1 :: _state_body
    }

    private fun onExitOfS11p11() {
                // SCE-MAP: test364.scxml:17 :: s11p11 :: _state_body
    }

    private fun onExitOfS11p111() {
                // SCE-MAP: test364.scxml:18 :: s11p111 :: _state_body
    }

    private fun onExitOfS11p112() {
                // SCE-MAP: test364.scxml:19 :: s11p112 :: _state_body
    }

    private fun onExitOfS11p12() {
                // SCE-MAP: test364.scxml:25 :: s11p12 :: _state_body
    }

    private fun onExitOfS11p121() {
                // SCE-MAP: test364.scxml:26 :: s11p121 :: _state_body
    }

    private fun onExitOfS11p122() {
                // SCE-MAP: test364.scxml:27 :: s11p122 :: _state_body
    }

    private fun onExitOfS2() {
                // SCE-MAP: test364.scxml:35 :: s2 :: _state_body
    }

    private fun onExitOfS21() {
                // SCE-MAP: test364.scxml:40 :: s21 :: _state_body
    }

    private fun onExitOfS211() {
                // SCE-MAP: test364.scxml:41 :: s211 :: _state_body
    }

    private fun onExitOfS21p1() {
                // SCE-MAP: test364.scxml:42 :: s21p1 :: _state_body
    }

    private fun onExitOfS21p11() {
                // SCE-MAP: test364.scxml:43 :: s21p11 :: _state_body
    }

    private fun onExitOfS21p111() {
                // SCE-MAP: test364.scxml:44 :: s21p111 :: _state_body
    }

    private fun onExitOfS21p112() {
                // SCE-MAP: test364.scxml:45 :: s21p112 :: _state_body
    }

    private fun onExitOfS21p12() {
                // SCE-MAP: test364.scxml:51 :: s21p12 :: _state_body
    }

    private fun onExitOfS21p121() {
                // SCE-MAP: test364.scxml:52 :: s21p121 :: _state_body
    }

    private fun onExitOfS21p122() {
                // SCE-MAP: test364.scxml:53 :: s21p122 :: _state_body
    }

    private fun onExitOfS3() {
                // SCE-MAP: test364.scxml:61 :: s3 :: _state_body
    }

    private fun onExitOfS31() {
                // SCE-MAP: test364.scxml:63 :: s31 :: _state_body
    }

    private fun onExitOfS311() {
                // SCE-MAP: test364.scxml:64 :: s311 :: _state_body
    }

    private fun onExitOfS3111() {
                // SCE-MAP: test364.scxml:65 :: s3111 :: _state_body
    }

    private fun onExitOfS3112() {
                // SCE-MAP: test364.scxml:68 :: s3112 :: _state_body
    }

    private fun onExitOfS312() {
                // SCE-MAP: test364.scxml:69 :: s312 :: _state_body
    }

    private fun onExitOfS32() {
                // SCE-MAP: test364.scxml:70 :: s32 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test364.scxml:7 :: _machine
    override fun executeTransitionContent(source: Test364State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
