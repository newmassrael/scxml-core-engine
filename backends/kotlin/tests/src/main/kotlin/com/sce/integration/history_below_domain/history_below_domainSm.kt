// SCE-GENERATED — DO NOT EDIT
// source-hash: 3d3799e72d7867b4bd83ddf45a82f6b64a85aac544d54c27c79fbe048445980e
// source: history_below_domain.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/history_below_domain/history_below_domain.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: history_below_domain.scxml:26 :: _machine

package com.sce.integration.history_below_domain

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface HistoryBelowDomainState : State {
    data object A : HistoryBelowDomainState
    data object A1 : HistoryBelowDomainState
    data object A2 : HistoryBelowDomainState
    data object B1 : HistoryBelowDomainState
    data object B2 : HistoryBelowDomainState
    data object FailEnteredAgain : HistoryBelowDomainState
    data object FailRefilled : HistoryBelowDomainState
    data object FailSteps : HistoryBelowDomainState
    data object FailTarget : HistoryBelowDomainState
    data object P : HistoryBelowDomainState
    data object Q : HistoryBelowDomainState
    data object R1 : HistoryBelowDomainState
    data object R2 : HistoryBelowDomainState
    data object Settled : HistoryBelowDomainState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface HistoryBelowDomainEvent : Event {
    data object Check : HistoryBelowDomainEvent
    data object E : HistoryBelowDomainEvent
    sealed interface Error : HistoryBelowDomainEvent {
        data object Execution : Error
    }
    data object F : HistoryBelowDomainEvent
    data object G : HistoryBelowDomainEvent
}
// --- State Machine (W3C SCXML) ---

class HistoryBelowDomainStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<HistoryBelowDomainState, HistoryBelowDomainEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `entered_p` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_p` was assigned a value of another type, or the engine refused.
     */
    fun enteredP(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_p")

    /**
     * §scxml-5.3: what the `entered_q` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_q` was assigned a value of another type, or the engine refused.
     */
    fun enteredQ(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_q")

    /**
     * §scxml-5.3: what the `entered_r1` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_r1` was assigned a value of another type, or the engine refused.
     */
    fun enteredR1(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_r1")

    /**
     * §scxml-5.3: what the `entered_a` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_a` was assigned a value of another type, or the engine refused.
     */
    fun enteredA(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_a")

    /**
     * §scxml-5.3: what the `entered_a1` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_a1` was assigned a value of another type, or the engine refused.
     */
    fun enteredA1(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_a1")

    /**
     * §scxml-5.3: what the `entered_a2` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_a2` was assigned a value of another type, or the engine refused.
     */
    fun enteredA2(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_a2")

    /**
     * §scxml-5.3: what the `entered_r2` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_r2` was assigned a value of another type, or the engine refused.
     */
    fun enteredR2(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_r2")

    /**
     * §scxml-5.3: what the `entered_b1` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_b1` was assigned a value of another type, or the engine refused.
     */
    fun enteredB1(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_b1")

    /**
     * §scxml-5.3: what the `entered_b2` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_b2` was assigned a value of another type, or the engine refused.
     */
    fun enteredB2(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_b2")

    override val initialState: HistoryBelowDomainState = HistoryBelowDomainState.A1

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = false

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = false

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.3: State hierarchy parent mapping
    override fun parentOf(state: HistoryBelowDomainState): HistoryBelowDomainState? = when (state) {
        is HistoryBelowDomainState.A -> HistoryBelowDomainState.R1
        is HistoryBelowDomainState.A1 -> HistoryBelowDomainState.A
        is HistoryBelowDomainState.A2 -> HistoryBelowDomainState.A
        is HistoryBelowDomainState.B1 -> HistoryBelowDomainState.R2
        is HistoryBelowDomainState.B2 -> HistoryBelowDomainState.R2
        is HistoryBelowDomainState.Q -> HistoryBelowDomainState.P
        is HistoryBelowDomainState.R1 -> HistoryBelowDomainState.Q
        is HistoryBelowDomainState.R2 -> HistoryBelowDomainState.Q
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: HistoryBelowDomainState): Boolean = when (state) {
        is HistoryBelowDomainState.A -> true
        is HistoryBelowDomainState.P -> true
        is HistoryBelowDomainState.R1 -> true
        is HistoryBelowDomainState.R2 -> true
        else -> false
    }


    // W3C SCXML 3.4: Check if state is a parallel state
    override fun isParallelState(state: HistoryBelowDomainState): Boolean = when (state) {
        is HistoryBelowDomainState.Q -> true
        else -> false
    }


    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: HistoryBelowDomainState): Boolean = when (state) {
        is HistoryBelowDomainState.FailEnteredAgain -> true
        is HistoryBelowDomainState.FailRefilled -> true
        is HistoryBelowDomainState.FailSteps -> true
        is HistoryBelowDomainState.FailTarget -> true
        is HistoryBelowDomainState.Settled -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: HistoryBelowDomainState): List<HistoryBelowDomainState> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: HistoryBelowDomainState): List<EntryTarget<HistoryBelowDomainState, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<HistoryBelowDomainState, HistoryId>>
        get() = documentInitialTargetList

    // W3C SCXML 3.10: the state a <history> is declared in.
    override fun historyParentOf(history: HistoryId): HistoryBelowDomainState = historyParents.getValue(history)

    // W3C SCXML 3.10.2: a <history>'s default transition target, as written.
    override fun historyDefaultTargetsOf(history: HistoryId): List<EntryTarget<HistoryBelowDomainState, HistoryId>> =
        historyDefaultTargets.getValue(history)

    // W3C SCXML 3.10: a state's <history> children, each with whether it is
    // deep — what the runtime records as the state is exited.
    override fun historiesOf(state: HistoryBelowDomainState): List<Pair<HistoryId, Boolean>> =
        historiesByParent[state] ?: emptyList()

    private companion object {
        /** W3C SCXML 3.10: the `h` <history> (deep). */
        val historyH: HistoryId get() = HistoryId(0)

        val childStates: Map<HistoryBelowDomainState, List<HistoryBelowDomainState>> = LinkedHashMap<HistoryBelowDomainState, List<HistoryBelowDomainState>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<HistoryBelowDomainState, List<HistoryBelowDomainState>>) {
            table[HistoryBelowDomainState.A] = listOf(HistoryBelowDomainState.A1, HistoryBelowDomainState.A2)
            table[HistoryBelowDomainState.P] = listOf(HistoryBelowDomainState.Q)
            table[HistoryBelowDomainState.Q] = listOf(HistoryBelowDomainState.R1, HistoryBelowDomainState.R2)
            table[HistoryBelowDomainState.R1] = listOf(HistoryBelowDomainState.A)
            table[HistoryBelowDomainState.R2] = listOf(HistoryBelowDomainState.B1, HistoryBelowDomainState.B2)
        }


        val initialTargets: Map<HistoryBelowDomainState, List<EntryTarget<HistoryBelowDomainState, HistoryId>>> = LinkedHashMap<HistoryBelowDomainState, List<EntryTarget<HistoryBelowDomainState, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<HistoryBelowDomainState, List<EntryTarget<HistoryBelowDomainState, HistoryId>>>) {
            table[HistoryBelowDomainState.A] = listOf(StateTarget(HistoryBelowDomainState.A1))
            table[HistoryBelowDomainState.P] = listOf(StateTarget(HistoryBelowDomainState.Q))
            table[HistoryBelowDomainState.R1] = listOf(StateTarget(HistoryBelowDomainState.A))
            table[HistoryBelowDomainState.R2] = listOf(StateTarget(HistoryBelowDomainState.B1))
        }


        val documentInitialTargetList: List<EntryTarget<HistoryBelowDomainState, HistoryId>> =
            listOf(StateTarget(HistoryBelowDomainState.P))

        val historyParents: Map<HistoryId, HistoryBelowDomainState> = LinkedHashMap<HistoryId, HistoryBelowDomainState>().also {
            historyParentsPart0(it)
        }

        private fun historyParentsPart0(table: MutableMap<HistoryId, HistoryBelowDomainState>) {
            table[historyH] = HistoryBelowDomainState.P
        }


        val historyDefaultTargets: Map<HistoryId, List<EntryTarget<HistoryBelowDomainState, HistoryId>>> = LinkedHashMap<HistoryId, List<EntryTarget<HistoryBelowDomainState, HistoryId>>>().also {
            historyDefaultTargetsPart0(it)
        }

        private fun historyDefaultTargetsPart0(table: MutableMap<HistoryId, List<EntryTarget<HistoryBelowDomainState, HistoryId>>>) {
            table[historyH] = listOf(StateTarget(HistoryBelowDomainState.A1))
        }


        val historiesByParent: Map<HistoryBelowDomainState, List<Pair<HistoryId, Boolean>>> = LinkedHashMap<HistoryBelowDomainState, List<Pair<HistoryId, Boolean>>>().also {
            historiesByParentPart0(it)
        }

        private fun historiesByParentPart0(table: MutableMap<HistoryBelowDomainState, List<Pair<HistoryId, Boolean>>>) {
            table[HistoryBelowDomainState.P] = listOf(historyH to true)
        }

    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: A1's transition 0, as the microstep reads it.
        val transitionA1At0 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.A1,
            listOf(StateTarget(HistoryBelowDomainState.A2)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: A2's transition 0, as the microstep reads it.
        val transitionA2At0 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.A2,
            listOf(HistoryTarget(historyH)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: B1's transition 0, as the microstep reads it.
        val transitionB1At0 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.B1,
            listOf(StateTarget(HistoryBelowDomainState.B2)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 0, as the microstep reads it.
        val transitionPAt0 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.FailEnteredAgain)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 1, as the microstep reads it.
        val transitionPAt1 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.FailEnteredAgain)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 2, as the microstep reads it.
        val transitionPAt2 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.FailEnteredAgain)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 3, as the microstep reads it.
        val transitionPAt3 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.FailEnteredAgain)),
            3,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 4, as the microstep reads it.
        val transitionPAt4 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.FailEnteredAgain)),
            4,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 5, as the microstep reads it.
        val transitionPAt5 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.FailRefilled)),
            5,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 6, as the microstep reads it.
        val transitionPAt6 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.FailTarget)),
            6,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 7, as the microstep reads it.
        val transitionPAt7 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.FailSteps)),
            7,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 8, as the microstep reads it.
        val transitionPAt8 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.FailSteps)),
            8,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: P's transition 9, as the microstep reads it.
        val transitionPAt9 = EnabledTransition<HistoryBelowDomainState, HistoryId>(
            HistoryBelowDomainState.P,
            listOf(StateTarget(HistoryBelowDomainState.Settled)),
            9,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): HistoryBelowDomainState? = when (stateId) {
        "A" -> HistoryBelowDomainState.A
        "A1" -> HistoryBelowDomainState.A1
        "A2" -> HistoryBelowDomainState.A2
        "B1" -> HistoryBelowDomainState.B1
        "B2" -> HistoryBelowDomainState.B2
        "failEnteredAgain" -> HistoryBelowDomainState.FailEnteredAgain
        "failRefilled" -> HistoryBelowDomainState.FailRefilled
        "failSteps" -> HistoryBelowDomainState.FailSteps
        "failTarget" -> HistoryBelowDomainState.FailTarget
        "P" -> HistoryBelowDomainState.P
        "Q" -> HistoryBelowDomainState.Q
        "R1" -> HistoryBelowDomainState.R1
        "R2" -> HistoryBelowDomainState.R2
        "settled" -> HistoryBelowDomainState.Settled
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: HistoryBelowDomainState): String = when (state) {
        is HistoryBelowDomainState.A -> "A"
        is HistoryBelowDomainState.A1 -> "A1"
        is HistoryBelowDomainState.A2 -> "A2"
        is HistoryBelowDomainState.B1 -> "B1"
        is HistoryBelowDomainState.B2 -> "B2"
        is HistoryBelowDomainState.FailEnteredAgain -> "failEnteredAgain"
        is HistoryBelowDomainState.FailRefilled -> "failRefilled"
        is HistoryBelowDomainState.FailSteps -> "failSteps"
        is HistoryBelowDomainState.FailTarget -> "failTarget"
        is HistoryBelowDomainState.P -> "P"
        is HistoryBelowDomainState.Q -> "Q"
        is HistoryBelowDomainState.R1 -> "R1"
        is HistoryBelowDomainState.R2 -> "R2"
        is HistoryBelowDomainState.Settled -> "settled"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: HistoryBelowDomainState): Int = when (state) {
        is HistoryBelowDomainState.A -> 3
        is HistoryBelowDomainState.A1 -> 4
        is HistoryBelowDomainState.A2 -> 5
        is HistoryBelowDomainState.B1 -> 7
        is HistoryBelowDomainState.B2 -> 8
        is HistoryBelowDomainState.FailEnteredAgain -> 10
        is HistoryBelowDomainState.FailRefilled -> 11
        is HistoryBelowDomainState.FailSteps -> 13
        is HistoryBelowDomainState.FailTarget -> 12
        is HistoryBelowDomainState.P -> 0
        is HistoryBelowDomainState.Q -> 1
        is HistoryBelowDomainState.R1 -> 2
        is HistoryBelowDomainState.R2 -> 6
        is HistoryBelowDomainState.Settled -> 9
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): HistoryBelowDomainEvent? = when (name) {
        "check" -> HistoryBelowDomainEvent.Check
        "e" -> HistoryBelowDomainEvent.E
        "error.execution" -> HistoryBelowDomainEvent.Error.Execution
        "f" -> HistoryBelowDomainEvent.F
        "g" -> HistoryBelowDomainEvent.G
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: HistoryBelowDomainEvent): String? = when (event) {
        is HistoryBelowDomainEvent.Check -> "check"
        is HistoryBelowDomainEvent.E -> "e"
        is HistoryBelowDomainEvent.Error.Execution -> "error.execution"
        is HistoryBelowDomainEvent.F -> "f"
        is HistoryBelowDomainEvent.G -> "g"
    }




    // --- Script Engine Helpers (W3C SCXML B.1) ---

    // docs/adr/0096: make this machine's script session, the first step of
    // every start (`initialize`, `start`, `enterAt`, and the start of a child
    // this machine is). The runtime's `makeScriptSession` takes the three steps
    // (create the session, which loads the shared library into it, then bind
    // the system variables), releases what a failed step made and answers the
    // failure, which refuses the start with nothing entered; a later start
    // asks for the session again.
    override fun establishScriptSession(): com.sce.runtime.ScriptSessionFailure? {
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        makeScriptSession(
            engine,
            "history_below_domain",
        )?.let { return it }

        // W3C SCXML 5.9.2: Register In() predicate callback, before any
        // `<data>` or top-level `<script>` can ask it
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        engine.setStateQueryCallback(sid) { stateId -> isStateActive(stateId) }
        return null
    }

    // W3C SCXML 5.3: initialize the datamodel in the session the start
    // established, before any state is entered: the document's <data>, its
    // states' early-bound <data>, then the top-level <script>s, the order of
    // interpret in Appendix D. §scxml-6.4: a value the invoke that started
    // this session handed it under the id of a top-level <data> is that
    // <data>'s initial value, declared in place of its own, so the scripts,
    // the <onentry>s and the conditions of the first macrostep read it; a
    // state's <data> never takes one, and a name no top-level <data> has is
    // not added (docs/adr/0098).
    override fun declareDatamodel() {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")

        declareVariablesPart0(engine, sid)

    }

    @Suppress("UNUSED_PARAMETER")
    private fun declareVariablesPart0(engine: ScxmlScriptEngine, sid: String) {
        // §scxml-6.4: 'entered_p' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_p", HistoryBelowDomainEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_p' with expr
            try {
                engine.setVariable(sid, "entered_p", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_p'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_q' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_q", HistoryBelowDomainEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_q' with expr
            try {
                engine.setVariable(sid, "entered_q", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_q'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_r1' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_r1", HistoryBelowDomainEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_r1' with expr
            try {
                engine.setVariable(sid, "entered_r1", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_r1'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_a' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_a", HistoryBelowDomainEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_a' with expr
            try {
                engine.setVariable(sid, "entered_a", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_a'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_a1' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_a1", HistoryBelowDomainEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_a1' with expr
            try {
                engine.setVariable(sid, "entered_a1", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_a1'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_a2' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_a2", HistoryBelowDomainEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_a2' with expr
            try {
                engine.setVariable(sid, "entered_a2", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_a2'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_r2' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_r2", HistoryBelowDomainEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_r2' with expr
            try {
                engine.setVariable(sid, "entered_r2", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_r2'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_b1' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_b1", HistoryBelowDomainEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_b1' with expr
            try {
                engine.setVariable(sid, "entered_b1", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_b1'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_b2' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_b2", HistoryBelowDomainEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_b2' with expr
            try {
                engine.setVariable(sid, "entered_b2", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_b2'> expr failed to evaluate")
            }
        }
    }

    // W3C SCXML 5.9: Guard evaluation with error.execution on failure
    //
    // The guard arrives as a `ScriptSource`, not a `String`: it carries the
    // language its text is in, so a machine generated for a Lua engine hands
    // over Lua the build-time frontend produced and one generated for an
    // ECMAScript engine hands over the author's own text — and the engine is
    // never left to guess which it got. The C++ sibling
    // (`process_transition.jinja2`) takes the same argument for the same
    // reason.
    private fun safeEvaluateGuard(guardExpr: com.sce.runtime.ScriptSource): Boolean =
        evaluateGuardRaising(guardExpr, "a <transition> cond failed to evaluate") ?: false

    // W3C SCXML 5.9.1 + 4.9: an <if> or <elseif> cond, evaluated and reported
    // as a transition guard is. A failure also runs [onFailure]: the <if>
    // still selects on `false`, and is then the element whose processing
    // raised, so its block ends after it.
    @Suppress("unused")
    private inline fun evaluateIfCond(guardExpr: com.sce.runtime.ScriptSource, onFailure: () -> Unit): Boolean {
        val result = evaluateGuardRaising(guardExpr, "an <if> cond failed to evaluate")
        if (result == null) onFailure()
        return result ?: false
    }

    // W3C SCXML 5.9.1: a cond that cannot be evaluated raises error.execution;
    // `null` says so, where a bare `false` could not.
    private fun evaluateGuardRaising(guardExpr: com.sce.runtime.ScriptSource, detail: String): Boolean? {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        return try {
            engine.evaluateCondition(sid, guardExpr)
        } catch (e: Exception) {
            raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
            null
        }
    }

    // W3C SCXML B.2: the value of an inline `<content>` body, serialized
    // for transport.
    //
    // The reading is decided at build time — `source` is already the
    // expression or string literal the clause's ordered readings give —
    // and this evaluates it *here*, at send time, rather than handing the
    // expression to whatever reads `_event.data` later. That distinction
    // is not academic: the two engines this backend runs on disagree
    // about what a data string is. QuickJS tries a JS evaluation before
    // falling back; Rhino goes straight from JSON to the normalized
    // string, so an expression handed to it arrives as its own source
    // text. `JSON.stringify` is what both of them can read back, and it
    // is the same shape the C++ backend transports.
    //
    // The serialization wraps BOTH halves, in each half's own language. A
    // wrapper composed around one of them only would build a `ScriptSource`
    // whose two strings no longer say the same thing, and the diagnostic that
    // reads `source` would name an expression the engine never ran. `JSON` is
    // a §scxml-B-2-9 name both engines carry. The Lua arm reads it where the
    // Lua runtime holds it, `_sce_engine.JSON`, since a document's variable is
    // a Lua global of its id and may be named `JSON`; the ECMAScript arm names
    // it as the author would, and the frontend lowers that to the same table.
    private fun evaluateSendContent(source: com.sce.runtime.ScriptSource): String {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        val serialized = when (source.language) {
            com.sce.runtime.ScriptLanguage.ECMAScript ->
                com.sce.runtime.ScriptSource.ecmascript("JSON.stringify((" + source.source + "))")
            com.sce.runtime.ScriptLanguage.Lua ->
                com.sce.runtime.ScriptSource.lua(
                    "_sce_engine.JSON.stringify((" + source.text + "))",
                    "JSON.stringify((" + source.source + "))",
                )
        }
        return try {
            engine.evaluateExpr(sid, serialized)?.toString() ?: ""
        } catch (e: Exception) {
            raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
            ""
        }
    }

    // W3C SCXML 5.3: Assignment via script engine
    //
    // Both halves carry a language: this engine's Lua arm splices the location
    // in front of `=` and runs the result, so a write target written in
    // ECMAScript has to have been lowered too. Same split as
    // `ScxmlScriptEngine.assign`.
    // Returns whether the assignment took place; on failure error.execution is
    // already raised, and the caller ends its block (W3C SCXML 4.9).
    private fun executeAssign(location: com.sce.runtime.ScriptSource, expr: com.sce.runtime.ScriptSource): Boolean {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        return try {
            engine.assign(sid, location, expr)
            true
        } catch (e: Exception) {
            raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
            false
        }
    }

    // W3C SCXML 5.8: Script block execution
    // Returns whether the script ran; on failure error.execution is already
    // raised, and the caller ends its block (W3C SCXML 4.9).
    private fun executeScriptBlock(script: com.sce.runtime.ScriptSource): Boolean {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        return try {
            engine.executeScript(sid, script)
            true
        } catch (e: Exception) {
            raisePlatformError(HistoryBelowDomainEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: HistoryBelowDomainEvent) {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        val meta = currentEventMetadata
        // §scxml-5.10: the name the event ARRIVED under, which is longer than its
        // member's when a name the document does not write was matched through a
        // prefix (§scxml-3.12.1).
        val eventName = meta.name.ifEmpty { eventNameOf(event) ?: return }
        // W3C SCXML 5.10.1: C++ classifyEventType — platform events override type
        val effectiveType = when {
            eventName.startsWith("done.") || eventName.startsWith("error.") -> "platform"
            else -> meta.type
        }
        // W3C SCXML 5.10.1 + C.1: `_event.origin` and `_event.origintype` are the
        // reply address the processor that delivered the event wrote where it
        // built it, as one value (docs/adr/0090): the SCXML processor's type and
        // the sender's published `_ioprocessors` location for an event a session
        // sent, a host's own pair for what a host named, the Mesh transport's
        // for a peer. Read here as written, with no conversion. An event no
        // processor stamped — an internal or platform event, a host-posted event
        // or reply that names no party, a BasicHTTP request — has none and is
        // handed over as the empty string, which the binding surfaces as blank
        // (undefined, §scxml-B-2-8): nothing is filled in for it, neither this
        // session's own address nor the SCXML processor's type.
        val eventOrigin = meta.origin
        // §scxml-B-2-8-1: the binding answers which rung the payload got, and
        // that answer used to end here. The ladder decided between a DOM, a
        // value and a space-normalized string, and the decision was dropped —
        // so a payload that announced structure and would not parse reached
        // the document as raw characters, every `_event.data.<field>` read
        // empty, and nothing anywhere could say so.
        //
        // Recorded on the spot rather than returned up: this class extends
        // `StateMachineEngine`, so the frame that binds already holds both the
        // reading and the event it belongs to — which is the pairing the count
        // needs.
        val payloadReading = engine.setCurrentEvent(
            sid,
            com.sce.runtime.SetCurrentEventArgs(
                name = eventName,
                data = meta.data,
                type = effectiveType,
                sendId = meta.sendId,
                origin = eventOrigin?.address ?: "",
                originType = eventOrigin?.processor ?: "",
                invokeId = meta.invokeId
            )
        )
        notePayloadReading(event, payloadReading)
    }



    // W3C SCXML 5.10: bind the event as the `_event` its transitions' guards
    // read — once, before the first guard runs, and not for an eventless
    // selection, which has no event of its own.
    override fun bindCurrentEvent(event: HistoryBelowDomainEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: HistoryBelowDomainState, event: HistoryBelowDomainEvent?): EnabledTransition<HistoryBelowDomainState, HistoryId>? = when (state) {
        is HistoryBelowDomainState.A1 -> firstEnabledTransitionOfA1(state, event)
        is HistoryBelowDomainState.A2 -> firstEnabledTransitionOfA2(state, event)
        is HistoryBelowDomainState.B1 -> firstEnabledTransitionOfB1(state, event)
        is HistoryBelowDomainState.P -> firstEnabledTransitionOfP(state, event)
        else -> null
    }


    // A1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfA1(state: HistoryBelowDomainState, event: HistoryBelowDomainEvent?): EnabledTransition<HistoryBelowDomainState, HistoryId>? = when {
        event is HistoryBelowDomainEvent.G -> TransitionsPart0.transitionA1At0
        else -> null
    }


    // A2's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfA2(state: HistoryBelowDomainState, event: HistoryBelowDomainEvent?): EnabledTransition<HistoryBelowDomainState, HistoryId>? = when {
        event is HistoryBelowDomainEvent.E -> TransitionsPart0.transitionA2At0
        else -> null
    }


    // B1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfB1(state: HistoryBelowDomainState, event: HistoryBelowDomainEvent?): EnabledTransition<HistoryBelowDomainState, HistoryId>? = when {
        event is HistoryBelowDomainEvent.F -> TransitionsPart0.transitionB1At0
        else -> null
    }


    // P's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfP(state: HistoryBelowDomainState, event: HistoryBelowDomainEvent?): EnabledTransition<HistoryBelowDomainState, HistoryId>? = when {
        event is HistoryBelowDomainEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_p, 1))", "entered_p != 1")) -> TransitionsPart0.transitionPAt0
        event is HistoryBelowDomainEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_q, 1))", "entered_q != 1")) -> TransitionsPart0.transitionPAt1
        event is HistoryBelowDomainEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_r1, 1))", "entered_r1 != 1")) -> TransitionsPart0.transitionPAt2
        event is HistoryBelowDomainEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_a, 1))", "entered_a != 1")) -> TransitionsPart0.transitionPAt3
        event is HistoryBelowDomainEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_r2, 1))", "entered_r2 != 1")) -> TransitionsPart0.transitionPAt4
        event is HistoryBelowDomainEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_b1, 1))", "entered_b1 != 1")) -> TransitionsPart0.transitionPAt5
        event is HistoryBelowDomainEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_a1, 2))", "entered_a1 != 2")) -> TransitionsPart0.transitionPAt6
        event is HistoryBelowDomainEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_a2, 1))", "entered_a2 != 1")) -> TransitionsPart0.transitionPAt7
        event is HistoryBelowDomainEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_b2, 1))", "entered_b2 != 1")) -> TransitionsPart0.transitionPAt8
        event is HistoryBelowDomainEvent.Check -> TransitionsPart0.transitionPAt9
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: history_below_domain.scxml:26 :: _machine
    override fun onEntry(state: HistoryBelowDomainState, isDefaultEntry: Boolean) {
        when (state) {
            is HistoryBelowDomainState.A -> onEntryOfA()
            is HistoryBelowDomainState.A1 -> onEntryOfA1()
            is HistoryBelowDomainState.A2 -> onEntryOfA2()
            is HistoryBelowDomainState.B1 -> onEntryOfB1()
            is HistoryBelowDomainState.B2 -> onEntryOfB2()
            is HistoryBelowDomainState.FailEnteredAgain -> onEntryOfFailEnteredAgain()
            is HistoryBelowDomainState.FailRefilled -> onEntryOfFailRefilled()
            is HistoryBelowDomainState.FailSteps -> onEntryOfFailSteps()
            is HistoryBelowDomainState.FailTarget -> onEntryOfFailTarget()
            is HistoryBelowDomainState.P -> onEntryOfP()
            is HistoryBelowDomainState.Q -> onEntryOfQ()
            is HistoryBelowDomainState.R1 -> onEntryOfR1()
            is HistoryBelowDomainState.R2 -> onEntryOfR2()
            is HistoryBelowDomainState.Settled -> onEntryOfSettled()
        }
    }


    private fun onEntryOfA() {
                // SCE-MAP: history_below_domain.scxml:50 :: A :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_a", "entered_a"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_a, 1)", "entered_a + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfA1() {
                // SCE-MAP: history_below_domain.scxml:52 :: A1 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_a1", "entered_a1"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_a1, 1)", "entered_a1 + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfA2() {
                // SCE-MAP: history_below_domain.scxml:56 :: A2 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_a2", "entered_a2"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_a2, 1)", "entered_a2 + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfB1() {
                // SCE-MAP: history_below_domain.scxml:64 :: B1 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_b1", "entered_b1"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_b1, 1)", "entered_b1 + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfB2() {
                // SCE-MAP: history_below_domain.scxml:68 :: B2 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_b2", "entered_b2"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_b2, 1)", "entered_b2 + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfFailEnteredAgain() {
                // SCE-MAP: history_below_domain.scxml:86 :: failEnteredAgain :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailRefilled() {
                // SCE-MAP: history_below_domain.scxml:87 :: failRefilled :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailSteps() {
                // SCE-MAP: history_below_domain.scxml:89 :: failSteps :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailTarget() {
                // SCE-MAP: history_below_domain.scxml:88 :: failTarget :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfP() {
                // SCE-MAP: history_below_domain.scxml:41 :: P :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_p", "entered_p"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_p, 1)", "entered_p + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfQ() {
                // SCE-MAP: history_below_domain.scxml:46 :: Q :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_q", "entered_q"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_q, 1)", "entered_q + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfR1() {
                // SCE-MAP: history_below_domain.scxml:48 :: R1 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_r1", "entered_r1"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_r1, 1)", "entered_r1 + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfR2() {
                // SCE-MAP: history_below_domain.scxml:62 :: R2 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_r2", "entered_r2"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_r2, 1)", "entered_r2 + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfSettled() {
                // SCE-MAP: history_below_domain.scxml:85 :: settled :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: history_below_domain.scxml:26 :: _machine
    override fun onExit(state: HistoryBelowDomainState) {
        when (state) {
            is HistoryBelowDomainState.A -> onExitOfA()
            is HistoryBelowDomainState.A1 -> onExitOfA1()
            is HistoryBelowDomainState.A2 -> onExitOfA2()
            is HistoryBelowDomainState.B1 -> onExitOfB1()
            is HistoryBelowDomainState.B2 -> onExitOfB2()
            is HistoryBelowDomainState.FailEnteredAgain -> onExitOfFailEnteredAgain()
            is HistoryBelowDomainState.FailRefilled -> onExitOfFailRefilled()
            is HistoryBelowDomainState.FailSteps -> onExitOfFailSteps()
            is HistoryBelowDomainState.FailTarget -> onExitOfFailTarget()
            is HistoryBelowDomainState.P -> onExitOfP()
            is HistoryBelowDomainState.Q -> onExitOfQ()
            is HistoryBelowDomainState.R1 -> onExitOfR1()
            is HistoryBelowDomainState.R2 -> onExitOfR2()
            is HistoryBelowDomainState.Settled -> onExitOfSettled()
        }
    }


    private fun onExitOfA() {
                // SCE-MAP: history_below_domain.scxml:50 :: A :: _state_body
    }

    private fun onExitOfA1() {
                // SCE-MAP: history_below_domain.scxml:52 :: A1 :: _state_body
    }

    private fun onExitOfA2() {
                // SCE-MAP: history_below_domain.scxml:56 :: A2 :: _state_body
    }

    private fun onExitOfB1() {
                // SCE-MAP: history_below_domain.scxml:64 :: B1 :: _state_body
    }

    private fun onExitOfB2() {
                // SCE-MAP: history_below_domain.scxml:68 :: B2 :: _state_body
    }

    private fun onExitOfFailEnteredAgain() {
                // SCE-MAP: history_below_domain.scxml:86 :: failEnteredAgain :: _state_body
    }

    private fun onExitOfFailRefilled() {
                // SCE-MAP: history_below_domain.scxml:87 :: failRefilled :: _state_body
    }

    private fun onExitOfFailSteps() {
                // SCE-MAP: history_below_domain.scxml:89 :: failSteps :: _state_body
    }

    private fun onExitOfFailTarget() {
                // SCE-MAP: history_below_domain.scxml:88 :: failTarget :: _state_body
    }

    private fun onExitOfP() {
                // SCE-MAP: history_below_domain.scxml:41 :: P :: _state_body
    }

    private fun onExitOfQ() {
                // SCE-MAP: history_below_domain.scxml:46 :: Q :: _state_body
    }

    private fun onExitOfR1() {
                // SCE-MAP: history_below_domain.scxml:48 :: R1 :: _state_body
    }

    private fun onExitOfR2() {
                // SCE-MAP: history_below_domain.scxml:62 :: R2 :: _state_body
    }

    private fun onExitOfSettled() {
                // SCE-MAP: history_below_domain.scxml:85 :: settled :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: history_below_domain.scxml:26 :: _machine
    override fun executeTransitionContent(source: HistoryBelowDomainState, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
