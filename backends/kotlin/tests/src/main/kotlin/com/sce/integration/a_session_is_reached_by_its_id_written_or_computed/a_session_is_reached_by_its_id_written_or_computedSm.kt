// SCE-GENERATED — DO NOT EDIT
// source-hash: 4b5058df4ff33826000bf001294793953fe3b7a01a4b33834577b276203f74e7
// source: a_session_is_reached_by_its_id_written_or_computed.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_session_is_reached_by_its_id_written_or_computed/a_session_is_reached_by_its_id_written_or_computed.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:36 :: _machine

package com.sce.integration.a_session_is_reached_by_its_id_written_or_computed

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface ASessionIsReachedByItsIdWrittenOrComputedState : State {
    data object Done : ASessionIsReachedByItsIdWrittenOrComputedState
    data object Run : ASessionIsReachedByItsIdWrittenOrComputedState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface ASessionIsReachedByItsIdWrittenOrComputedEvent : Event {
    sealed interface Done : ASessionIsReachedByItsIdWrittenOrComputedEvent {
        data object Invoke : Done
    }
    data object Down : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object DownAck : ASessionIsReachedByItsIdWrittenOrComputedEvent
    sealed interface Error : ASessionIsReachedByItsIdWrittenOrComputedEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Greeted : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object HelloA : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object HelloB : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object Lost : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object SelfBare : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object SelfLocated : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object SelfNamed : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object Settle : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object SiblingReached : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object SiblingRefused : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object TryB : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object UpLocated : ASessionIsReachedByItsIdWrittenOrComputedEvent
    data object UpNamed : ASessionIsReachedByItsIdWrittenOrComputedEvent
}
// --- State Machine (W3C SCXML) ---

class ASessionIsReachedByItsIdWrittenOrComputedStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<ASessionIsReachedByItsIdWrittenOrComputedState, ASessionIsReachedByItsIdWrittenOrComputedEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `selfBare` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `selfBare` was assigned a value of another type, or the engine refused.
     */
    fun selfBare(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "selfBare")

    /**
     * §scxml-5.3: what the `selfNamed` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `selfNamed` was assigned a value of another type, or the engine refused.
     */
    fun selfNamed(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "selfNamed")

    /**
     * §scxml-5.3: what the `selfLocated` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `selfLocated` was assigned a value of another type, or the engine refused.
     */
    fun selfLocated(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "selfLocated")

    /**
     * §scxml-5.3: what the `parentNamed` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `parentNamed` was assigned a value of another type, or the engine refused.
     */
    fun parentNamed(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "parentNamed")

    /**
     * §scxml-5.3: what the `parentLocated` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `parentLocated` was assigned a value of another type, or the engine refused.
     */
    fun parentLocated(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "parentLocated")

    /**
     * §scxml-5.3: what the `childLocated` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `childLocated` was assigned a value of another type, or the engine refused.
     */
    fun childLocated(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "childLocated")

    /**
     * §scxml-5.3: what the `siblingRefused` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `siblingRefused` was assigned a value of another type, or the engine refused.
     */
    fun siblingRefused(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "siblingRefused")

    /**
     * §scxml-5.3: what the `siblingReached` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `siblingReached` was assigned a value of another type, or the engine refused.
     */
    fun siblingReached(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "siblingReached")

    /**
     * §scxml-5.3: what the `commErrors` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `commErrors` was assigned a value of another type, or the engine refused.
     */
    fun commErrors(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "commErrors")

    /**
     * §scxml-5.3: what the `afterMissing` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterMissing` was assigned a value of another type, or the engine refused.
     */
    fun afterMissing(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterMissing")

    /**
     * §scxml-5.3: what the `afterMissingLocated` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterMissingLocated` was assigned a value of another type, or the engine refused.
     */
    fun afterMissingLocated(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterMissingLocated")

    /**
     * §scxml-5.3: what the `afterNonAscii` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterNonAscii` was assigned a value of another type, or the engine refused.
     */
    fun afterNonAscii(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterNonAscii")

    /**
     * §scxml-5.3: what the `afterNotText` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterNotText` was assigned a value of another type, or the engine refused.
     */
    fun afterNotText(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterNotText")

    /**
     * §scxml-5.3: what the `afterBarePrefix` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterBarePrefix` was assigned a value of another type, or the engine refused.
     */
    fun afterBarePrefix(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterBarePrefix")

    /**
     * §scxml-5.3: what the `afterInvokeName` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterInvokeName` was assigned a value of another type, or the engine refused.
     */
    fun afterInvokeName(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterInvokeName")

    /**
     * §scxml-5.3: what the `greetings` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `greetings` was assigned a value of another type, or the engine refused.
     */
    fun greetings(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "greetings")

    /**
     * §scxml-5.3: what the `addrA` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `addrA` was assigned a value of another type, or the engine refused.
     */
    fun addrA(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "addrA")

    /**
     * §scxml-5.3: what the `addrB` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `addrB` was assigned a value of another type, or the engine refused.
     */
    fun addrB(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "addrB")

    override val initialState: ASessionIsReachedByItsIdWrittenOrComputedState = ASessionIsReachedByItsIdWrittenOrComputedState.Run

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
    override fun isFinalState(state: ASessionIsReachedByItsIdWrittenOrComputedState): Boolean = when (state) {
        is ASessionIsReachedByItsIdWrittenOrComputedState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>> =
            listOf(StateTarget(ASessionIsReachedByItsIdWrittenOrComputedState.Run))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: run's transition 0, as the microstep reads it.
        val transitionRunAt0 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 1, as the microstep reads it.
        val transitionRunAt1 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 2, as the microstep reads it.
        val transitionRunAt2 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 3, as the microstep reads it.
        val transitionRunAt3 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            3,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 4, as the microstep reads it.
        val transitionRunAt4 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            4,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 5, as the microstep reads it.
        val transitionRunAt5 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            5,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 6, as the microstep reads it.
        val transitionRunAt6 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            6,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 7, as the microstep reads it.
        val transitionRunAt7 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            7,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 8, as the microstep reads it.
        val transitionRunAt8 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            8,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 9, as the microstep reads it.
        val transitionRunAt9 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            9,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 10, as the microstep reads it.
        val transitionRunAt10 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            10,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 11, as the microstep reads it.
        val transitionRunAt11 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            emptyList(),
            11,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 12, as the microstep reads it.
        val transitionRunAt12 = EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>(
            ASessionIsReachedByItsIdWrittenOrComputedState.Run,
            listOf(StateTarget(ASessionIsReachedByItsIdWrittenOrComputedState.Done)),
            12,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): ASessionIsReachedByItsIdWrittenOrComputedState? = when (stateId) {
        "done" -> ASessionIsReachedByItsIdWrittenOrComputedState.Done
        "run" -> ASessionIsReachedByItsIdWrittenOrComputedState.Run
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: ASessionIsReachedByItsIdWrittenOrComputedState): String = when (state) {
        is ASessionIsReachedByItsIdWrittenOrComputedState.Done -> "done"
        is ASessionIsReachedByItsIdWrittenOrComputedState.Run -> "run"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: ASessionIsReachedByItsIdWrittenOrComputedState): Int = when (state) {
        is ASessionIsReachedByItsIdWrittenOrComputedState.Done -> 1
        is ASessionIsReachedByItsIdWrittenOrComputedState.Run -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): ASessionIsReachedByItsIdWrittenOrComputedEvent? = when (name) {
        "done.invoke" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.Done.Invoke
        "down" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.Down
        "downAck" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.DownAck
        "error.communication" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication
        "error.execution" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution
        "greeted" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.Greeted
        "helloA" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.HelloA
        "helloB" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.HelloB
        "lost" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.Lost
        "selfBare" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfBare
        "selfLocated" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfLocated
        "selfNamed" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfNamed
        "settle" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.Settle
        "siblingReached" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.SiblingReached
        "siblingRefused" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.SiblingRefused
        "tryB" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.TryB
        "upLocated" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.UpLocated
        "upNamed" -> ASessionIsReachedByItsIdWrittenOrComputedEvent.UpNamed
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: ASessionIsReachedByItsIdWrittenOrComputedEvent): String? = when (event) {
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.Done.Invoke -> "done.invoke"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.Down -> "down"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.DownAck -> "downAck"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication -> "error.communication"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution -> "error.execution"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.Greeted -> "greeted"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.HelloA -> "helloA"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.HelloB -> "helloB"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.Lost -> "lost"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfBare -> "selfBare"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfLocated -> "selfLocated"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfNamed -> "selfNamed"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.Settle -> "settle"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.SiblingReached -> "siblingReached"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.SiblingRefused -> "siblingRefused"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.TryB -> "tryB"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.UpLocated -> "upLocated"
        is ASessionIsReachedByItsIdWrittenOrComputedEvent.UpNamed -> "upNamed"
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
            "a_session_is_reached_by_its_id_written_or_computed",
        )?.let { return it }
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
        // §scxml-6.4: 'selfBare' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "selfBare", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'selfBare' with expr
            try {
                engine.setVariable(sid, "selfBare", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='selfBare'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'selfNamed' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "selfNamed", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'selfNamed' with expr
            try {
                engine.setVariable(sid, "selfNamed", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='selfNamed'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'selfLocated' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "selfLocated", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'selfLocated' with expr
            try {
                engine.setVariable(sid, "selfLocated", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='selfLocated'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'parentNamed' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "parentNamed", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'parentNamed' with expr
            try {
                engine.setVariable(sid, "parentNamed", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='parentNamed'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'parentLocated' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "parentLocated", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'parentLocated' with expr
            try {
                engine.setVariable(sid, "parentLocated", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='parentLocated'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'childLocated' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "childLocated", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'childLocated' with expr
            try {
                engine.setVariable(sid, "childLocated", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='childLocated'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'siblingRefused' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "siblingRefused", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'siblingRefused' with expr
            try {
                engine.setVariable(sid, "siblingRefused", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='siblingRefused'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'siblingReached' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "siblingReached", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'siblingReached' with expr
            try {
                engine.setVariable(sid, "siblingReached", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='siblingReached'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'commErrors' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "commErrors", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'commErrors' with expr
            try {
                engine.setVariable(sid, "commErrors", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='commErrors'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterMissing' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterMissing", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterMissing' with expr
            try {
                engine.setVariable(sid, "afterMissing", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterMissing'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterMissingLocated' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterMissingLocated", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterMissingLocated' with expr
            try {
                engine.setVariable(sid, "afterMissingLocated", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterMissingLocated'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterNonAscii' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterNonAscii", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterNonAscii' with expr
            try {
                engine.setVariable(sid, "afterNonAscii", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterNonAscii'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterNotText' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterNotText", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterNotText' with expr
            try {
                engine.setVariable(sid, "afterNotText", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterNotText'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterBarePrefix' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterBarePrefix", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterBarePrefix' with expr
            try {
                engine.setVariable(sid, "afterBarePrefix", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterBarePrefix'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterInvokeName' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterInvokeName", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterInvokeName' with expr
            try {
                engine.setVariable(sid, "afterInvokeName", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterInvokeName'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'greetings' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "greetings", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'greetings' with expr
            try {
                engine.setVariable(sid, "greetings", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='greetings'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'addrA' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "addrA", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'addrA' with expr
            try {
                engine.setVariable(sid, "addrA", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"\"", "''")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='addrA'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'addrB' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "addrB", ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'addrB' with expr
            try {
                engine.setVariable(sid, "addrB", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"\"", "''")))
            } catch (e: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='addrB'> expr failed to evaluate")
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
            raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: ASessionIsReachedByItsIdWrittenOrComputedEvent) {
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
    override fun bindCurrentEvent(event: ASessionIsReachedByItsIdWrittenOrComputedEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: ASessionIsReachedByItsIdWrittenOrComputedState, event: ASessionIsReachedByItsIdWrittenOrComputedEvent?): EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>? = when (state) {
        is ASessionIsReachedByItsIdWrittenOrComputedState.Run -> firstEnabledTransitionOfRun(state, event)
        else -> null
    }


    // run's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRun(state: ASessionIsReachedByItsIdWrittenOrComputedState, event: ASessionIsReachedByItsIdWrittenOrComputedEvent?): EnabledTransition<ASessionIsReachedByItsIdWrittenOrComputedState, HistoryId>? = when {
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication -> TransitionsPart0.transitionRunAt0
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfBare -> TransitionsPart0.transitionRunAt1
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfNamed -> TransitionsPart0.transitionRunAt2
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfLocated -> TransitionsPart0.transitionRunAt3
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.UpNamed -> TransitionsPart0.transitionRunAt4
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.UpLocated -> TransitionsPart0.transitionRunAt5
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.DownAck -> TransitionsPart0.transitionRunAt6
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.SiblingRefused -> TransitionsPart0.transitionRunAt7
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.SiblingReached -> TransitionsPart0.transitionRunAt8
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.HelloA -> TransitionsPart0.transitionRunAt9
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.HelloB -> TransitionsPart0.transitionRunAt10
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.Greeted -> TransitionsPart0.transitionRunAt11
        event is ASessionIsReachedByItsIdWrittenOrComputedEvent.Settle -> TransitionsPart0.transitionRunAt12
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:36 :: _machine
    override fun onEntry(state: ASessionIsReachedByItsIdWrittenOrComputedState, isDefaultEntry: Boolean) {
        when (state) {
            is ASessionIsReachedByItsIdWrittenOrComputedState.Done -> onEntryOfDone()
            is ASessionIsReachedByItsIdWrittenOrComputedState.Run -> onEntryOfRun()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:188 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfRun() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:60 :: run :: _state_body
                // W3C SCXML 3.8: Onentry block 1/7
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
"#_scxml_",
ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfBare,
"selfBare",
                sendData,
0L,
                "__send_3",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> target is not a target", "__send_3")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> target names a session this processor cannot reach", "__send_3")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("(\"#_scxml_\" .. _scxml_tostring(_sessionid))", "'#_scxml_' + _sessionid")))
            } catch (_: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_4")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_4")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_4")
                return@send true
            }
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            if (com.sce.runtime.SendHelper.isMeshTarget(_rt)) {
            // W3C SCXML 6.2.5: "sce:mesh" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "sce:mesh",
                eventName = "selfNamed",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_4",
                eventData = sendData,
                // SCE_MESH.md §mesh-10.7: the invokeid of the event being
                // processed now, carried back out as a W3C child's send to its
                // parent carries it (§scxml-6.4.1).
                invokeId = currentEventMetadata.invokeId
            )
            val hostServed = performHostSend(hostRequest)
            // W3C SCXML 6.2: a declared type with no handler registered is,
            // from the document's side, a processor the platform does not
            // support — the act it asked for was performed by nobody. Same
            // event as an undeclared type, so a wiring mistake cannot read
            // as success.
            if (hostServed == null && !hasEventProcessor("sce:mesh")) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_4")
            }
            } else {
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
_rt,
ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfNamed,
"selfNamed",
                sendData,
0L,
                "__send_4",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_4")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_4")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("_ioprocessors.scxml.location", "_ioprocessors['scxml'].location")))
            } catch (_: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_5")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_5")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_5")
                return@send true
            }
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            if (com.sce.runtime.SendHelper.isMeshTarget(_rt)) {
            // W3C SCXML 6.2.5: "sce:mesh" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "sce:mesh",
                eventName = "selfLocated",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_5",
                eventData = sendData,
                // SCE_MESH.md §mesh-10.7: the invokeid of the event being
                // processed now, carried back out as a W3C child's send to its
                // parent carries it (§scxml-6.4.1).
                invokeId = currentEventMetadata.invokeId
            )
            val hostServed = performHostSend(hostRequest)
            // W3C SCXML 6.2: a declared type with no handler registered is,
            // from the document's side, a processor the platform does not
            // support — the act it asked for was performed by nobody. Same
            // event as an undeclared type, so a wiring mistake cannot read
            // as success.
            if (hostServed == null && !hasEventProcessor("sce:mesh")) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_5")
            }
            } else {
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
_rt,
ASessionIsReachedByItsIdWrittenOrComputedEvent.SelfLocated,
"selfLocated",
                sendData,
0L,
                "__send_5",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_5")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_5")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
                // W3C SCXML 3.8: Onentry block 2/7
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
"#_scxml_nosuch",
ASessionIsReachedByItsIdWrittenOrComputedEvent.Lost,
"lost",
                sendData,
0L,
                "__send_6",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> target is not a target", "__send_6")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> target names a session this processor cannot reach", "__send_6")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterMissing", "afterMissing"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 3/7
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
"sce://scxml/nosuch",
ASessionIsReachedByItsIdWrittenOrComputedEvent.Lost,
"lost",
                sendData,
0L,
                "__send_7",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> target is not a target", "__send_7")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> target names a session this processor cannot reach", "__send_7")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterMissingLocated", "afterMissingLocated"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 4/7
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
"sce://scxml/%C3%A9t%C3%A9",
ASessionIsReachedByItsIdWrittenOrComputedEvent.Lost,
"lost",
                sendData,
0L,
                "__send_8",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> target is not a target", "__send_8")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> target names a session this processor cannot reach", "__send_8")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterNonAscii", "afterNonAscii"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 5/7
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
"sce://scxml/%FF",
ASessionIsReachedByItsIdWrittenOrComputedEvent.Lost,
"lost",
                sendData,
0L,
                "__send_9",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> target is not a target", "__send_9")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> target names a session this processor cannot reach", "__send_9")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterNotText", "afterNotText"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 6/7
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
"sce://scxml/",
ASessionIsReachedByItsIdWrittenOrComputedEvent.Lost,
"lost",
                sendData,
0L,
                "__send_10",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> target is not a target", "__send_10")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> target names a session this processor cannot reach", "__send_10")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterBarePrefix", "afterBarePrefix"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 7/7
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("\"#_scxml_kidA\"", "'#_scxml_kidA'")))
            } catch (_: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_11")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_11")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_11")
                return@send true
            }
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            if (com.sce.runtime.SendHelper.isMeshTarget(_rt)) {
            // W3C SCXML 6.2.5: "sce:mesh" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "sce:mesh",
                eventName = "lost",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_11",
                eventData = sendData,
                // SCE_MESH.md §mesh-10.7: the invokeid of the event being
                // processed now, carried back out as a W3C child's send to its
                // parent carries it (§scxml-6.4.1).
                invokeId = currentEventMetadata.invokeId
            )
            val hostServed = performHostSend(hostRequest)
            // W3C SCXML 6.2: a declared type with no handler registered is,
            // from the document's side, a processor the platform does not
            // support — the act it asked for was performed by nobody. Same
            // event as an undeclared type, so a wiring mistake cannot read
            // as success.
            if (hostServed == null && !hasEventProcessor("sce:mesh")) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_11")
            }
            } else {
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
_rt,
ASessionIsReachedByItsIdWrittenOrComputedEvent.Lost,
"lost",
                sendData,
0L,
                "__send_11",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_11")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_11")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterInvokeName", "afterInvokeName"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("kidA", ASessionIsReachedByItsIdWrittenOrComputedState.Run)
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("kidB", ASessionIsReachedByItsIdWrittenOrComputedState.Run)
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
    private fun deferStaticInvoke(invokeId: String, state: ASessionIsReachedByItsIdWrittenOrComputedState) {
        when (invokeId) {
            "kidA" -> startInvokeOfRunAt0(state)
            "kidB" -> startInvokeOfRunAt1(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfRunAt0(state: ASessionIsReachedByItsIdWrittenOrComputedState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "run.${nextInvokeStart("kidA")}.kidA"
                deferInvoke(state, generatedInvokeId) {
                        // W3C SCXML 6.4: the arguments are evaluated when the <invoke>
                        // is executed — at macrostep end, where this deferred body
                        // runs — not when the state was entered.
                        assertScriptSession()
                        val engineInv = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val sidInv = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val invokeParams = mutableMapOf<String, Any?>()
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["parentName"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("_sessionid", "_sessionid"))
                        } catch (_: Exception) {
                            raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='parentName'> could not be read")
                        }
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["parentAddr"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("_ioprocessors.scxml.location", "_ioprocessors['scxml'].location"))
                        } catch (_: Exception) {
                            raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='parentAddr'> could not be read")
                        }

                    val childSM = adoptChild(ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzuaStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("kidA", childSM, false, ASessionIsReachedByItsIdWrittenOrComputedEvent.Done.Invoke, "", generatedInvokeId, "", "a_session_is_reached_by_its_id_written_or_computed__sce_synth_invoke__0zkidzua", "kidA")
                }
            }
    }

    private fun startInvokeOfRunAt1(state: ASessionIsReachedByItsIdWrittenOrComputedState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "run.${nextInvokeStart("kidB")}.kidB"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(ASessionIsReachedByItsIdWrittenOrComputedSceSynthInvoke0zkidzubStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("kidB", childSM, false, ASessionIsReachedByItsIdWrittenOrComputedEvent.Done.Invoke, "", generatedInvokeId, "", "a_session_is_reached_by_its_id_written_or_computed__sce_synth_invoke__0zkidzub", "kidB")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:36 :: _machine
    override fun onExit(state: ASessionIsReachedByItsIdWrittenOrComputedState) {
        when (state) {
            is ASessionIsReachedByItsIdWrittenOrComputedState.Done -> onExitOfDone()
            is ASessionIsReachedByItsIdWrittenOrComputedState.Run -> onExitOfRun()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:188 :: done :: _state_body
    }

    private fun onExitOfRun() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:60 :: run :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(ASessionIsReachedByItsIdWrittenOrComputedState.Run)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("kidA")
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("kidB")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:36 :: _machine
    override fun executeTransitionContent(source: ASessionIsReachedByItsIdWrittenOrComputedState, transitionIndex: Int) {
        when (source) {
            is ASessionIsReachedByItsIdWrittenOrComputedState.Run -> transitionContentOfRun(transitionIndex)
            else -> {}
        }
    }


    // The content of `run`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfRun(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfRunAt0()
            1 -> transitionContentOfRunAt1()
            2 -> transitionContentOfRunAt2()
            3 -> transitionContentOfRunAt3()
            4 -> transitionContentOfRunAt4()
            5 -> transitionContentOfRunAt5()
            6 -> transitionContentOfRunAt6()
            7 -> transitionContentOfRunAt7()
            8 -> transitionContentOfRunAt8()
            9 -> transitionContentOfRunAt9()
            10 -> transitionContentOfRunAt10()
            11 -> transitionContentOfRunAt11()
            else -> {}
        }
    }


    private fun transitionContentOfRunAt0() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:137 :: run :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("commErrors", "commErrors"), com.sce.runtime.ScriptSource.lua("_scxml_add(commErrors, 1)", "commErrors + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt1() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:140 :: run :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("selfBare", "selfBare"), com.sce.runtime.ScriptSource.lua("_scxml_add(selfBare, 1)", "selfBare + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt2() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:143 :: run :: _transition_2


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("selfNamed", "selfNamed"), com.sce.runtime.ScriptSource.lua("_scxml_add(selfNamed, 1)", "selfNamed + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt3() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:146 :: run :: _transition_3


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("selfLocated", "selfLocated"), com.sce.runtime.ScriptSource.lua("_scxml_add(selfLocated, 1)", "selfLocated + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt4() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:149 :: run :: _transition_4


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("parentNamed", "parentNamed"), com.sce.runtime.ScriptSource.lua("_scxml_add(parentNamed, 1)", "parentNamed + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt5() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:152 :: run :: _transition_5


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("parentLocated", "parentLocated"), com.sce.runtime.ScriptSource.lua("_scxml_add(parentLocated, 1)", "parentLocated + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt6() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:155 :: run :: _transition_6


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("childLocated", "childLocated"), com.sce.runtime.ScriptSource.lua("_scxml_add(childLocated, 1)", "childLocated + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt7() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:158 :: run :: _transition_7


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("siblingRefused", "siblingRefused"), com.sce.runtime.ScriptSource.lua("_scxml_add(siblingRefused, 1)", "siblingRefused + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt8() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:161 :: run :: _transition_8


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("siblingReached", "siblingReached"), com.sce.runtime.ScriptSource.lua("_scxml_add(siblingReached, 1)", "siblingReached + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt9() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:164 :: run :: _transition_9


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("addrA", "addrA"), com.sce.runtime.ScriptSource.lua("_event.origin", "_event.origin"))) {
                return
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("greetings", "greetings"), com.sce.runtime.ScriptSource.lua("_scxml_add(greetings, 1)", "greetings + 1"))) {
                return
            }


            var ifCondFailed1 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("(greetings == 2)", "greetings === 2")) { ifCondFailed1 = true }) {

            raiseInternal(ASessionIsReachedByItsIdWrittenOrComputedEvent.Greeted)
            }
            if (ifCondFailed1) {
                return
            }
    }

    private fun transitionContentOfRunAt10() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:171 :: run :: _transition_10


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("addrB", "addrB"), com.sce.runtime.ScriptSource.lua("_event.origin", "_event.origin"))) {
                return
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("greetings", "greetings"), com.sce.runtime.ScriptSource.lua("_scxml_add(greetings, 1)", "greetings + 1"))) {
                return
            }


            var ifCondFailed2 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("(greetings == 2)", "greetings === 2")) { ifCondFailed2 = true }) {

            raiseInternal(ASessionIsReachedByItsIdWrittenOrComputedEvent.Greeted)
            }
            if (ifCondFailed2) {
                return
            }
    }

    private fun transitionContentOfRunAt11() {
                // SCE-MAP: a_session_is_reached_by_its_id_written_or_computed.scxml:178 :: run :: _transition_11


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("addrA", "addrA")))
            } catch (_: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_0")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_0")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_0")
                return@send true
            }
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            if (com.sce.runtime.SendHelper.isMeshTarget(_rt)) {
            // W3C SCXML 6.2.5: "sce:mesh" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "sce:mesh",
                eventName = "down",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_0",
                eventData = sendData,
                // SCE_MESH.md §mesh-10.7: the invokeid of the event being
                // processed now, carried back out as a W3C child's send to its
                // parent carries it (§scxml-6.4.1).
                invokeId = currentEventMetadata.invokeId
            )
            val hostServed = performHostSend(hostRequest)
            // W3C SCXML 6.2: a declared type with no handler registered is,
            // from the document's side, a processor the platform does not
            // support — the act it asked for was performed by nobody. Same
            // event as an undeclared type, so a wiring mistake cannot read
            // as success.
            if (hostServed == null && !hasEventProcessor("sce:mesh")) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_0")
            }
            } else {
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
_rt,
ASessionIsReachedByItsIdWrittenOrComputedEvent.Down,
"down",
                sendData,
0L,
                "__send_0",
                ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_0")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_0")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            var paramFailed = false
            assertScriptSession()
            val payloadEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val payloadSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            val sendPayload = mutableMapOf<String, Any?>()
            try {
                putParam(sendPayload, "addr", payloadEngine.evaluateExpr(payloadSid, com.sce.runtime.ScriptSource.lua("addrB", "addrB")))
            } catch (_: Exception) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<send> <param name='addr'> could not be read")
                paramFailed = true
            }

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("kidA", "tryB", sendData)) {
                raisePlatformError(ASessionIsReachedByItsIdWrittenOrComputedEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_kidA'> names an invocation that is not running", "__send_1")
                return@send true
            }
            paramFailed
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_2", 300000L, ASessionIsReachedByItsIdWrittenOrComputedEvent.Settle, EventMetadata.sentBy(sessionId, sendId = "__send_2", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }
}
