// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A run that ended leaves nothing for the next run its engine starts
// (docs/adr/0132). Appendix D's exitInterpreter ends a run, and what it left is
// its own: the events its internal queue still held and the delayed sends it
// armed. A start empties both, and the macrostep it begins has its whole
// budget, while the count of macrosteps stopped at the budget is the engine's
// over its life. Before this, a run that ended in a top-level final with an
// event raised handed it to the next `initialize`, and a run stopped in a
// macrostep its budget cut short started again with that macrostep still
// stopped.
//
// The Kotlin sibling of the Rust runtime's
// `a_new_run_takes_nothing_an_ended_run_left.rs`. The machine is written by
// hand, flat:
//
//     boot (initial)  eventless -> idle
//     idle            finish -> done, raising leftover on the way
//                     leftover -> moved
//                     arm -> armed; wait -> waiting; spin -> spinA
//     armed           its exit raises leftover
//     waiting         its entry sends leftover a second ahead; finish -> done
//     spinA, spinB    eventless into each other
//     moved
//     done (final)  its entry ends the run

package com.sce.runtime

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

private sealed interface NewRunState : State {
    data object Boot : NewRunState
    data object Idle : NewRunState
    data object Armed : NewRunState
    data object Waiting : NewRunState
    data object SpinA : NewRunState
    data object SpinB : NewRunState
    data object Moved : NewRunState
    data object Done : NewRunState
}

private sealed interface NewRunEvent : Event {
    data object Finish : NewRunEvent
    data object Leftover : NewRunEvent
    data object Arm : NewRunEvent
    data object Wait : NewRunEvent
    data object Spin : NewRunEvent
}

/**
 * The machine above, as a generated machine would answer it. [raiseAtStart] has
 * the declaration of its datamodel raise leftover, as a `<data>` that fails
 * raises `error.execution` there.
 */
private class NewRunMachine(
    private val raiseAtStart: Boolean = false,
) : StateMachineEngine<NewRunState, NewRunEvent>() {
    override val initialState: NewRunState = NewRunState.Boot

    override fun declareDatamodel() {
        if (raiseAtStart) raiseInternal(NewRunEvent.Leftover)
    }

    override fun isFinalState(state: NewRunState): Boolean = state == NewRunState.Done

    override fun firstEnabledTransition(
        state: NewRunState,
        event: NewRunEvent?,
    ): EnabledTransition<NewRunState, HistoryId>? {
        val target: NewRunState = when (state) {
            NewRunState.Boot -> if (event == null) NewRunState.Idle else null
            NewRunState.Idle -> when (event) {
                NewRunEvent.Finish -> NewRunState.Done
                NewRunEvent.Leftover -> NewRunState.Moved
                NewRunEvent.Arm -> NewRunState.Armed
                NewRunEvent.Wait -> NewRunState.Waiting
                NewRunEvent.Spin -> NewRunState.SpinA
                null -> null
            }
            NewRunState.Waiting -> if (event == NewRunEvent.Finish) NewRunState.Done else null
            NewRunState.SpinA -> if (event == null) NewRunState.SpinB else null
            NewRunState.SpinB -> if (event == null) NewRunState.SpinA else null
            else -> null
        } ?: return null
        val raises = state == NewRunState.Idle && event == NewRunEvent.Finish
        return EnabledTransition(
            state,
            listOf(StateTarget(target)),
            if (raises) FINISH_RAISES else 0,
            hasActions = raises,
            isInternal = false,
        )
    }

    override fun onEntry(state: NewRunState, isDefaultEntry: Boolean) {
        when (state) {
            NewRunState.Waiting -> scheduleSend("late", 1_000_000L, NewRunEvent.Leftover)
            // The entry of a top-level final ends the run, as the entry a
            // generated machine writes for one does; the engine does not end a
            // run on [isFinalState] alone.
            NewRunState.Done -> markFinalStateReached()
            else -> Unit
        }
    }

    override fun onExit(state: NewRunState) {
        if (state == NewRunState.Armed) raiseInternal(NewRunEvent.Leftover)
    }

    override fun executeTransitionContent(source: NewRunState, transitionIndex: Int) {
        if (source == NewRunState.Idle && transitionIndex == FINISH_RAISES) raiseInternal(NewRunEvent.Leftover)
    }

    /** Arm leftover [delayUs] microseconds ahead, as a `<send delay>` does. */
    fun armLeftover(delayUs: Long) = scheduleSend("soon", delayUs, NewRunEvent.Leftover)

    companion object {
        /** The one transition whose content runs: idle's finish, which raises leftover. */
        const val FINISH_RAISES = 1
    }
}

class ANewRunTakesNothingAnEndedRunLeftTest {

    /** The machine on a clock the test moves, started. */
    private fun started(): NewRunMachine {
        val sm = NewRunMachine()
        sm.clock = ManualClock()
        sm.initialize()
        assertEquals(NewRunState.Idle, sm.currentState.value, "the start's macrostep takes boot's eventless transition")
        return sm
    }

    /** The host hands the machine [event] and lets it take it. */
    private fun NewRunMachine.deliver(event: NewRunEvent) {
        send(event)
        tick()
    }

    /**
     * A run that ended in a top-level final with the event its last transition
     * raised still queued leaves that event to no one: started again, the
     * machine rests in idle, where leftover would have moved it.
     */
    @Test
    fun aNewRunIsDeliveredNoneOfTheEventsAnEndedRunRaised() {
        val sm = started()
        try {
            sm.deliver(NewRunEvent.Finish)
            assertEquals(NewRunState.Done, sm.terminalState, "finish ends the run in the top-level final")

            sm.initialize()
            assertEquals(
                NewRunState.Idle,
                sm.currentState.value,
                "the new run took the event the ended run raised",
            )
            assertNull(sm.terminalState, "the new run has not ended")

            // The event is one the new run takes when it is its own.
            sm.deliver(NewRunEvent.Leftover)
            assertEquals(NewRunState.Moved, sm.currentState.value)
        } finally {
            sm.cleanup()
        }
    }

    /**
     * A run the host stops exits armed, whose exit raises leftover with no loop
     * left to take it. The next run is delivered none of it.
     */
    @Test
    fun aNewRunIsDeliveredNoneOfTheEventsAStoppedRunsExitRaised() {
        val sm = started()
        try {
            sm.deliver(NewRunEvent.Arm)
            assertEquals(NewRunState.Armed, sm.currentState.value)

            sm.stop()
            sm.initialize()
            assertEquals(
                NewRunState.Idle,
                sm.currentState.value,
                "the new run took the event the stopped run's exit raised",
            )
        } finally {
            sm.cleanup()
        }
    }

    /**
     * A run that ended with a delayed send still waiting leaves it to no one:
     * the new run reaches the moment it was due and is not delivered it.
     */
    @Test
    fun aNewRunIsDeliveredNoneOfTheSendsAnEndedRunArmed() {
        val sm = started()
        try {
            sm.deliver(NewRunEvent.Wait)
            assertEquals(NewRunState.Waiting, sm.currentState.value)
            sm.deliver(NewRunEvent.Finish)
            assertEquals(NewRunState.Done, sm.terminalState, "finish ends the run with the send still waiting")

            sm.initialize()
            sm.advanceTimeMs(2000L)
            assertEquals(
                NewRunState.Idle,
                sm.currentState.value,
                "the new run was delivered the send the ended run armed a second before it ended",
            )
        } finally {
            sm.cleanup()
        }
    }

    /**
     * A run stopped inside a macrostep its budget cut short starts again with
     * the budget whole: the start's own macrostep takes boot's eventless
     * transition, and the count of macrosteps stopped at the budget is kept.
     */
    @Test
    fun aNewRunBeginsItsMacrostepWithTheWholeBudget() {
        val sm = started()
        try {
            sm.deliver(NewRunEvent.Spin)
            assertEquals(1, sm.truncatedMacrosteps(), "the eventless cycle is stopped at the budget")

            sm.stop()
            sm.initialize()
            assertEquals(
                NewRunState.Idle,
                sm.currentState.value,
                "the start's macrostep was refused by the budget the stopped run spent",
            )
            assertEquals(1, sm.truncatedMacrosteps(), "the count is the engine's over its life")
        } finally {
            sm.cleanup()
        }
    }

    /**
     * What a start raises while it declares the datamodel is that run's own:
     * the start empties what an ended run left before the datamodel, so the
     * event is taken, at the first start and at a start after a run. The
     * macrostep the start begins takes boot's eventless transition and then
     * leftover, which moves the machine from idle to moved.
     */
    @Test
    fun aNewRunTakesWhatItsOwnStartRaised() {
        val sm = NewRunMachine(raiseAtStart = true)
        sm.clock = ManualClock()
        try {
            sm.initialize()
            assertEquals(
                NewRunState.Moved,
                sm.currentState.value,
                "the first start dropped the event its datamodel raised",
            )

            sm.stop()
            sm.initialize()
            assertEquals(
                NewRunState.Moved,
                sm.currentState.value,
                "a start after a run dropped the event its own datamodel raised",
            )
        } finally {
            sm.cleanup()
        }
    }

    /**
     * A delay is held to its microsecond from the send to the deadline
     * (docs/adr/0134, "Amended 2026-12-08"): a send 300 microseconds ahead is
     * not delivered a microsecond before then and is delivered at it, not at
     * the next whole millisecond.
     */
    @Test
    fun aDelayBelowAMillisecondIsDueAtItsMicrosecond() {
        val sm = started()
        try {
            sm.armLeftover(300L)
            assertEquals(300L, sm.timeUntilNextScheduledUs())
            assertEquals(
                1L,
                sm.timeUntilNextScheduledMs(),
                "a wait of 0.3ms is a whole millisecond to a host that counts them",
            )
            sm.advanceTimeUs(299L)
            assertEquals(
                NewRunState.Idle,
                sm.currentState.value,
                "leftover was delivered a microsecond before its delay",
            )
            sm.advanceTimeUs(1L)
            assertEquals(NewRunState.Moved, sm.currentState.value, "leftover was not delivered at its delay")
            assertEquals(300L, sm.nowUs())
            assertEquals(0L, sm.nowMs())
        } finally {
            sm.cleanup()
        }
    }
}
