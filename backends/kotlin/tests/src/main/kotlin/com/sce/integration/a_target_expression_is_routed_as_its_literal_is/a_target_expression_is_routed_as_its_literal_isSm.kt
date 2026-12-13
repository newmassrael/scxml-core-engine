// SCE-GENERATED — DO NOT EDIT
// source-hash: 727dc4e641e5354370e1916310a7e6dd3837a7ec7fa73ba2f0888d444be5f4e4
// source: a_target_expression_is_routed_as_its_literal_is.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_target_expression_is_routed_as_its_literal_is/a_target_expression_is_routed_as_its_literal_is.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:47 :: _machine

package com.sce.integration.a_target_expression_is_routed_as_its_literal_is

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface ATargetExpressionIsRoutedAsItsLiteralIsState : State {
    data object Done : ATargetExpressionIsRoutedAsItsLiteralIsState
    data object Run : ATargetExpressionIsRoutedAsItsLiteralIsState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface ATargetExpressionIsRoutedAsItsLiteralIsEvent : Event {
    sealed interface Done : ATargetExpressionIsRoutedAsItsLiteralIsEvent {
        data object Invoke : Done
    }
    sealed interface Error : ATargetExpressionIsRoutedAsItsLiteralIsEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Hello : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object InLater : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object InNow : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object KAckLater : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object KAckNow : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object KLater : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object KNow : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object Lost : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object SAckLater : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object SAckNow : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object SLater : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object SNow : ATargetExpressionIsRoutedAsItsLiteralIsEvent
    data object Settle : ATargetExpressionIsRoutedAsItsLiteralIsEvent
}
// --- State Machine (W3C SCXML) ---

class ATargetExpressionIsRoutedAsItsLiteralIsStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<ATargetExpressionIsRoutedAsItsLiteralIsState, ATargetExpressionIsRoutedAsItsLiteralIsEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `tInternal` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `tInternal` was assigned a value of another type, or the engine refused.
     */
    fun tInternal(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "tInternal")

    /**
     * §scxml-5.3: what the `tKid` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `tKid` was assigned a value of another type, or the engine refused.
     */
    fun tKid(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "tKid")

    /**
     * §scxml-5.3: what the `tStranger` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `tStranger` was assigned a value of another type, or the engine refused.
     */
    fun tStranger(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "tStranger")

    /**
     * §scxml-5.3: what the `tParent` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `tParent` was assigned a value of another type, or the engine refused.
     */
    fun tParent(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "tParent")

    /**
     * §scxml-5.3: what the `tBogus` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `tBogus` was assigned a value of another type, or the engine refused.
     */
    fun tBogus(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "tBogus")

    /**
     * §scxml-5.3: what the `kidLoc` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `kidLoc` was assigned a value of another type, or the engine refused.
     */
    fun kidLoc(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "kidLoc")

    /**
     * §scxml-5.3: what the `internalNow` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `internalNow` was assigned a value of another type, or the engine refused.
     */
    fun internalNow(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "internalNow")

    /**
     * §scxml-5.3: what the `internalLater` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `internalLater` was assigned a value of another type, or the engine refused.
     */
    fun internalLater(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "internalLater")

    /**
     * §scxml-5.3: what the `kidNow` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `kidNow` was assigned a value of another type, or the engine refused.
     */
    fun kidNow(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "kidNow")

    /**
     * §scxml-5.3: what the `kidLater` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `kidLater` was assigned a value of another type, or the engine refused.
     */
    fun kidLater(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "kidLater")

    /**
     * §scxml-5.3: what the `sessNow` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `sessNow` was assigned a value of another type, or the engine refused.
     */
    fun sessNow(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "sessNow")

    /**
     * §scxml-5.3: what the `sessLater` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `sessLater` was assigned a value of another type, or the engine refused.
     */
    fun sessLater(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "sessLater")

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
     * §scxml-5.3: what the `execErrors` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `execErrors` was assigned a value of another type, or the engine refused.
     */
    fun execErrors(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "execErrors")

    /**
     * §scxml-5.3: what the `afterStranger` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterStranger` was assigned a value of another type, or the engine refused.
     */
    fun afterStranger(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterStranger")

    /**
     * §scxml-5.3: what the `afterStrangerLater` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterStrangerLater` was assigned a value of another type, or the engine refused.
     */
    fun afterStrangerLater(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterStrangerLater")

    /**
     * §scxml-5.3: what the `afterOrphan` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterOrphan` was assigned a value of another type, or the engine refused.
     */
    fun afterOrphan(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterOrphan")

    /**
     * §scxml-5.3: what the `afterOrphanLater` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterOrphanLater` was assigned a value of another type, or the engine refused.
     */
    fun afterOrphanLater(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterOrphanLater")

    /**
     * §scxml-5.3: what the `afterBogus` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterBogus` was assigned a value of another type, or the engine refused.
     */
    fun afterBogus(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterBogus")

    /**
     * §scxml-5.3: what the `afterBogusLater` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterBogusLater` was assigned a value of another type, or the engine refused.
     */
    fun afterBogusLater(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterBogusLater")

    override val initialState: ATargetExpressionIsRoutedAsItsLiteralIsState = ATargetExpressionIsRoutedAsItsLiteralIsState.Run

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
    override fun isFinalState(state: ATargetExpressionIsRoutedAsItsLiteralIsState): Boolean = when (state) {
        is ATargetExpressionIsRoutedAsItsLiteralIsState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>> =
            listOf(StateTarget(ATargetExpressionIsRoutedAsItsLiteralIsState.Run))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: run's transition 0, as the microstep reads it.
        val transitionRunAt0 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 1, as the microstep reads it.
        val transitionRunAt1 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 2, as the microstep reads it.
        val transitionRunAt2 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 3, as the microstep reads it.
        val transitionRunAt3 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            emptyList(),
            3,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 4, as the microstep reads it.
        val transitionRunAt4 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            emptyList(),
            4,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 5, as the microstep reads it.
        val transitionRunAt5 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            emptyList(),
            5,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 6, as the microstep reads it.
        val transitionRunAt6 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            emptyList(),
            6,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 7, as the microstep reads it.
        val transitionRunAt7 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            emptyList(),
            7,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 8, as the microstep reads it.
        val transitionRunAt8 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            emptyList(),
            8,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 9, as the microstep reads it.
        val transitionRunAt9 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsState.Run,
            listOf(StateTarget(ATargetExpressionIsRoutedAsItsLiteralIsState.Done)),
            9,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): ATargetExpressionIsRoutedAsItsLiteralIsState? = when (stateId) {
        "done" -> ATargetExpressionIsRoutedAsItsLiteralIsState.Done
        "run" -> ATargetExpressionIsRoutedAsItsLiteralIsState.Run
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: ATargetExpressionIsRoutedAsItsLiteralIsState): String = when (state) {
        is ATargetExpressionIsRoutedAsItsLiteralIsState.Done -> "done"
        is ATargetExpressionIsRoutedAsItsLiteralIsState.Run -> "run"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: ATargetExpressionIsRoutedAsItsLiteralIsState): Int = when (state) {
        is ATargetExpressionIsRoutedAsItsLiteralIsState.Done -> 1
        is ATargetExpressionIsRoutedAsItsLiteralIsState.Run -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): ATargetExpressionIsRoutedAsItsLiteralIsEvent? = when (name) {
        "done.invoke" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.Done.Invoke
        "error.communication" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication
        "error.execution" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution
        "hello" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.Hello
        "inLater" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.InLater
        "inNow" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.InNow
        "kAckLater" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.KAckLater
        "kAckNow" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.KAckNow
        "kLater" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.KLater
        "kNow" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.KNow
        "lost" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.Lost
        "sAckLater" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.SAckLater
        "sAckNow" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.SAckNow
        "settle" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.Settle
        "sLater" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.SLater
        "sNow" -> ATargetExpressionIsRoutedAsItsLiteralIsEvent.SNow
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: ATargetExpressionIsRoutedAsItsLiteralIsEvent): String? = when (event) {
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Done.Invoke -> "done.invoke"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication -> "error.communication"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution -> "error.execution"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Hello -> "hello"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.InLater -> "inLater"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.InNow -> "inNow"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.KAckLater -> "kAckLater"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.KAckNow -> "kAckNow"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.KLater -> "kLater"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.KNow -> "kNow"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Lost -> "lost"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.SAckLater -> "sAckLater"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.SAckNow -> "sAckNow"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Settle -> "settle"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.SLater -> "sLater"
        is ATargetExpressionIsRoutedAsItsLiteralIsEvent.SNow -> "sNow"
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
            "a_target_expression_is_routed_as_its_literal_is",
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
        // §scxml-6.4: 'tInternal' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "tInternal", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'tInternal' with expr
            try {
                engine.setVariable(sid, "tInternal", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"#_internal\"", "'#_internal'")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='tInternal'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'tKid' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "tKid", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'tKid' with expr
            try {
                engine.setVariable(sid, "tKid", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"#_kid\"", "'#_kid'")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='tKid'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'tStranger' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "tStranger", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'tStranger' with expr
            try {
                engine.setVariable(sid, "tStranger", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"#_scxml_nosuch\"", "'#_scxml_nosuch'")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='tStranger'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'tParent' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "tParent", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'tParent' with expr
            try {
                engine.setVariable(sid, "tParent", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"#_parent\"", "'#_parent'")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='tParent'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'tBogus' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "tBogus", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'tBogus' with expr
            try {
                engine.setVariable(sid, "tBogus", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"bogus\"", "'bogus'")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='tBogus'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'kidLoc' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "kidLoc", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'kidLoc' with expr
            try {
                engine.setVariable(sid, "kidLoc", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"\"", "''")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='kidLoc'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'internalNow' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "internalNow", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'internalNow' with expr
            try {
                engine.setVariable(sid, "internalNow", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='internalNow'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'internalLater' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "internalLater", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'internalLater' with expr
            try {
                engine.setVariable(sid, "internalLater", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='internalLater'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'kidNow' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "kidNow", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'kidNow' with expr
            try {
                engine.setVariable(sid, "kidNow", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='kidNow'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'kidLater' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "kidLater", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'kidLater' with expr
            try {
                engine.setVariable(sid, "kidLater", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='kidLater'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'sessNow' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "sessNow", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'sessNow' with expr
            try {
                engine.setVariable(sid, "sessNow", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='sessNow'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'sessLater' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "sessLater", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'sessLater' with expr
            try {
                engine.setVariable(sid, "sessLater", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='sessLater'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'commErrors' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "commErrors", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'commErrors' with expr
            try {
                engine.setVariable(sid, "commErrors", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='commErrors'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'execErrors' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "execErrors", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'execErrors' with expr
            try {
                engine.setVariable(sid, "execErrors", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='execErrors'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterStranger' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterStranger", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterStranger' with expr
            try {
                engine.setVariable(sid, "afterStranger", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterStranger'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterStrangerLater' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterStrangerLater", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterStrangerLater' with expr
            try {
                engine.setVariable(sid, "afterStrangerLater", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterStrangerLater'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterOrphan' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterOrphan", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterOrphan' with expr
            try {
                engine.setVariable(sid, "afterOrphan", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterOrphan'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterOrphanLater' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterOrphanLater", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterOrphanLater' with expr
            try {
                engine.setVariable(sid, "afterOrphanLater", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterOrphanLater'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterBogus' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterBogus", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterBogus' with expr
            try {
                engine.setVariable(sid, "afterBogus", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterBogus'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterBogusLater' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterBogusLater", ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterBogusLater' with expr
            try {
                engine.setVariable(sid, "afterBogusLater", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterBogusLater'> expr failed to evaluate")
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
            raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: ATargetExpressionIsRoutedAsItsLiteralIsEvent) {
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
    override fun bindCurrentEvent(event: ATargetExpressionIsRoutedAsItsLiteralIsEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: ATargetExpressionIsRoutedAsItsLiteralIsState, event: ATargetExpressionIsRoutedAsItsLiteralIsEvent?): EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>? = when (state) {
        is ATargetExpressionIsRoutedAsItsLiteralIsState.Run -> firstEnabledTransitionOfRun(state, event)
        else -> null
    }


    // run's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRun(state: ATargetExpressionIsRoutedAsItsLiteralIsState, event: ATargetExpressionIsRoutedAsItsLiteralIsEvent?): EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsState, HistoryId>? = when {
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication -> TransitionsPart0.transitionRunAt0
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution -> TransitionsPart0.transitionRunAt1
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Hello -> TransitionsPart0.transitionRunAt2
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.InNow && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.type == \"internal\")", "_event.type === 'internal'")) -> TransitionsPart0.transitionRunAt3
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.InLater && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.type == \"internal\")", "_event.type === 'internal'")) -> TransitionsPart0.transitionRunAt4
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.KAckNow -> TransitionsPart0.transitionRunAt5
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.KAckLater -> TransitionsPart0.transitionRunAt6
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.SAckNow -> TransitionsPart0.transitionRunAt7
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.SAckLater -> TransitionsPart0.transitionRunAt8
        event is ATargetExpressionIsRoutedAsItsLiteralIsEvent.Settle -> TransitionsPart0.transitionRunAt9
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:47 :: _machine
    override fun onEntry(state: ATargetExpressionIsRoutedAsItsLiteralIsState, isDefaultEntry: Boolean) {
        when (state) {
            is ATargetExpressionIsRoutedAsItsLiteralIsState.Done -> onEntryOfDone()
            is ATargetExpressionIsRoutedAsItsLiteralIsState.Run -> onEntryOfRun()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:164 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfRun() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:73 :: run :: _state_body
                // W3C SCXML 3.8: Onentry block 1/6
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tStranger", "tStranger")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_7")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_7")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_7")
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
                sendId = "__send_7",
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
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_7")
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.Lost,
"lost",
                sendData,
0L,
                "__send_7",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_7")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_7")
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


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterStranger", "afterStranger"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 2/6
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tStranger", "tStranger")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_8")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_8")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_8")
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
                sendId = "__send_8",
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
            scheduleHostSend("__send_8", 10000L, hostRequest)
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.Lost,
"lost",
                sendData,
10000L,
                "__send_8",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_8")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_8")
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


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterStrangerLater", "afterStrangerLater"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 3/6
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tParent", "tParent")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_9")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_9")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_9")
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
                sendId = "__send_9",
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
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_9")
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.Lost,
"lost",
                sendData,
0L,
                "__send_9",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_9")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_9")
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


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterOrphan", "afterOrphan"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 4/6
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tParent", "tParent")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_10")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_10")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_10")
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
                sendId = "__send_10",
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
            scheduleHostSend("__send_10", 10000L, hostRequest)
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.Lost,
"lost",
                sendData,
10000L,
                "__send_10",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_10")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_10")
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


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterOrphanLater", "afterOrphanLater"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 5/6
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tBogus", "tBogus")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_11")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_11")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_11")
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
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_11")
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.Lost,
"lost",
                sendData,
0L,
                "__send_11",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_11")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_11")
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


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterBogus", "afterBogus"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 6/6
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tBogus", "tBogus")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_12")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_12")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_12")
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
                sendId = "__send_12",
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
            scheduleHostSend("__send_12", 10000L, hostRequest)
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.Lost,
"lost",
                sendData,
10000L,
                "__send_12",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_12")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_12")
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


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterBogusLater", "afterBogusLater"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("kid", ATargetExpressionIsRoutedAsItsLiteralIsState.Run)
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
    private fun deferStaticInvoke(invokeId: String, state: ATargetExpressionIsRoutedAsItsLiteralIsState) {
        when (invokeId) {
            "kid" -> startInvokeOfRunAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfRunAt0(state: ATargetExpressionIsRoutedAsItsLiteralIsState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "run.${nextInvokeStart("kid")}.kid"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("kid", childSM, false, ATargetExpressionIsRoutedAsItsLiteralIsEvent.Done.Invoke, "", generatedInvokeId, "", "a_target_expression_is_routed_as_its_literal_is__sce_synth_invoke__kid", "kid")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:47 :: _machine
    override fun onExit(state: ATargetExpressionIsRoutedAsItsLiteralIsState) {
        when (state) {
            is ATargetExpressionIsRoutedAsItsLiteralIsState.Done -> onExitOfDone()
            is ATargetExpressionIsRoutedAsItsLiteralIsState.Run -> onExitOfRun()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:164 :: done :: _state_body
    }

    private fun onExitOfRun() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:73 :: run :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(ATargetExpressionIsRoutedAsItsLiteralIsState.Run)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("kid")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:47 :: _machine
    override fun executeTransitionContent(source: ATargetExpressionIsRoutedAsItsLiteralIsState, transitionIndex: Int) {
        when (source) {
            is ATargetExpressionIsRoutedAsItsLiteralIsState.Run -> transitionContentOfRun(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfRunAt0() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:127 :: run :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("commErrors", "commErrors"), com.sce.runtime.ScriptSource.lua("_scxml_add(commErrors, 1)", "commErrors + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt1() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:130 :: run :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("execErrors", "execErrors"), com.sce.runtime.ScriptSource.lua("_scxml_add(execErrors, 1)", "execErrors + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt2() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:133 :: run :: _transition_2


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("kidLoc", "kidLoc"), com.sce.runtime.ScriptSource.lua("_event.origin", "_event.origin"))) {
                return
            }


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tInternal", "tInternal")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_0")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_0")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_0")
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
                eventName = "inNow",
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
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_0")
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.InNow,
"inNow",
                sendData,
0L,
                "__send_0",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_0")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_0")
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
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tInternal", "tInternal")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_1")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_1")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_1")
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
                eventName = "inLater",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_1",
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
            scheduleHostSend("__send_1", 10000L, hostRequest)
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.InLater,
"inLater",
                sendData,
10000L,
                "__send_1",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_1")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_1")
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
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tKid", "tKid")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_2")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_2")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_2")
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
                eventName = "kNow",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_2",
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
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_2")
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.KNow,
"kNow",
                sendData,
0L,
                "__send_2",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_2")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_2")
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
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tKid", "tKid")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_3")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_3")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_3")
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
                eventName = "kLater",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_3",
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
            scheduleHostSend("__send_3", 10000L, hostRequest)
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.KLater,
"kLater",
                sendData,
10000L,
                "__send_3",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_3")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_3")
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
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("kidLoc", "kidLoc")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_4")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_4")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_4")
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
                eventName = "sNow",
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
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_4")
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.SNow,
"sNow",
                sendData,
0L,
                "__send_4",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_4")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_4")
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
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("kidLoc", "kidLoc")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_5")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_5")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_5")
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
                eventName = "sLater",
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
            // W3C SCXML 6.2.4: a `delay` is a property of the SEND, not of the
            // processor it named. The engine performs the act from its
            // scheduler drain at the deadline, including the W3C SCXML 6.2
            // report for an act nobody performed. W3C SCXML 6.3: it lands in
            // the delayed-send queue under the send id, so a `<cancel>`
            // reaches it and the host never sees the act.
            scheduleHostSend("__send_5", 10000L, hostRequest)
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
ATargetExpressionIsRoutedAsItsLiteralIsEvent.SLater,
"sLater",
                sendData,
10000L,
                "__send_5",
                ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_5")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_5")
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
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_6", 300000L, ATargetExpressionIsRoutedAsItsLiteralIsEvent.Settle, EventMetadata.sentBy(sessionId, sendId = "__send_6", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfRunAt3() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:143 :: run :: _transition_3


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("internalNow", "internalNow"), com.sce.runtime.ScriptSource.lua("_scxml_add(internalNow, 1)", "internalNow + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt4() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:146 :: run :: _transition_4


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("internalLater", "internalLater"), com.sce.runtime.ScriptSource.lua("_scxml_add(internalLater, 1)", "internalLater + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt5() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:149 :: run :: _transition_5


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("kidNow", "kidNow"), com.sce.runtime.ScriptSource.lua("_scxml_add(kidNow, 1)", "kidNow + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt6() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:152 :: run :: _transition_6


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("kidLater", "kidLater"), com.sce.runtime.ScriptSource.lua("_scxml_add(kidLater, 1)", "kidLater + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt7() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:155 :: run :: _transition_7


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("sessNow", "sessNow"), com.sce.runtime.ScriptSource.lua("_scxml_add(sessNow, 1)", "sessNow + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt8() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:158 :: run :: _transition_8


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("sessLater", "sessLater"), com.sce.runtime.ScriptSource.lua("_scxml_add(sessLater, 1)", "sessLater + 1"))) {
                return
            }
    }
}
