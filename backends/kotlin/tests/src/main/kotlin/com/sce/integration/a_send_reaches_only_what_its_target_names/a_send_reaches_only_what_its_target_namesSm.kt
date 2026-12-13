// SCE-GENERATED — DO NOT EDIT
// source-hash: 0f1bfa983caaf70d2c074c82923a1ce8497543f0fb66b02d42558f479148c65b
// source: a_send_reaches_only_what_its_target_names.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_send_reaches_only_what_its_target_names/a_send_reaches_only_what_its_target_names.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:54 :: _machine

package com.sce.integration.a_send_reaches_only_what_its_target_names

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface ASendReachesOnlyWhatItsTargetNamesState : State {
    data object Done : ASendReachesOnlyWhatItsTargetNamesState
    data object Run : ASendReachesOnlyWhatItsTargetNamesState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface ASendReachesOnlyWhatItsTargetNamesEvent : Event {
    data object Bare : ASendReachesOnlyWhatItsTargetNamesEvent
    sealed interface Done : ASendReachesOnlyWhatItsTargetNamesEvent {
        data object Invoke : Done
    }
    sealed interface Error : ASendReachesOnlyWhatItsTargetNamesEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Hello : ASendReachesOnlyWhatItsTargetNamesEvent
    data object Lost : ASendReachesOnlyWhatItsTargetNamesEvent
    data object Ping : ASendReachesOnlyWhatItsTargetNamesEvent
    data object Pong : ASendReachesOnlyWhatItsTargetNamesEvent
    data object Refused : ASendReachesOnlyWhatItsTargetNamesEvent
    data object Settle : ASendReachesOnlyWhatItsTargetNamesEvent
}
// --- State Machine (W3C SCXML) ---

class ASendReachesOnlyWhatItsTargetNamesStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<ASendReachesOnlyWhatItsTargetNamesState, ASendReachesOnlyWhatItsTargetNamesEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `obj` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `obj` was assigned a value of another type, or the engine refused.
     *
     * The value as JSON text, serialised by the engine's own `JSON.stringify`
     * (§scxml-B-2) so the key order is the document's.
     */
    fun obj(): String? =
        com.sce.runtime.DatamodelRead.readJson(scriptEngine, scriptSessionId, "obj")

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
     * §scxml-5.3: what the `afterRefused` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterRefused` was assigned a value of another type, or the engine refused.
     */
    fun afterRefused(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterRefused")

    /**
     * §scxml-5.3: what the `afterNobody` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterNobody` was assigned a value of another type, or the engine refused.
     */
    fun afterNobody(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterNobody")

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
     * §scxml-5.3: what the `afterOrphanExpr` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterOrphanExpr` was assigned a value of another type, or the engine refused.
     */
    fun afterOrphanExpr(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterOrphanExpr")

    /**
     * §scxml-5.3: what the `afterOrphanExprLater` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterOrphanExprLater` was assigned a value of another type, or the engine refused.
     */
    fun afterOrphanExprLater(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterOrphanExprLater")

    /**
     * §scxml-5.3: what the `bareArrived` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `bareArrived` was assigned a value of another type, or the engine refused.
     */
    fun bareArrived(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "bareArrived")

    /**
     * §scxml-5.3: what the `pongOk` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `pongOk` was assigned a value of another type, or the engine refused.
     */
    fun pongOk(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "pongOk")

    override val initialState: ASendReachesOnlyWhatItsTargetNamesState = ASendReachesOnlyWhatItsTargetNamesState.Run

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = true

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = true

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: ASendReachesOnlyWhatItsTargetNamesState): Boolean = when (state) {
        is ASendReachesOnlyWhatItsTargetNamesState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>> =
            listOf(StateTarget(ASendReachesOnlyWhatItsTargetNamesState.Run))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: run's transition 0, as the microstep reads it.
        val transitionRunAt0 = EnabledTransition<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>(
            ASendReachesOnlyWhatItsTargetNamesState.Run,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 1, as the microstep reads it.
        val transitionRunAt1 = EnabledTransition<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>(
            ASendReachesOnlyWhatItsTargetNamesState.Run,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 2, as the microstep reads it.
        val transitionRunAt2 = EnabledTransition<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>(
            ASendReachesOnlyWhatItsTargetNamesState.Run,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 3, as the microstep reads it.
        val transitionRunAt3 = EnabledTransition<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>(
            ASendReachesOnlyWhatItsTargetNamesState.Run,
            emptyList(),
            3,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 4, as the microstep reads it.
        val transitionRunAt4 = EnabledTransition<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>(
            ASendReachesOnlyWhatItsTargetNamesState.Run,
            emptyList(),
            4,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 5, as the microstep reads it.
        val transitionRunAt5 = EnabledTransition<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>(
            ASendReachesOnlyWhatItsTargetNamesState.Run,
            emptyList(),
            5,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 6, as the microstep reads it.
        val transitionRunAt6 = EnabledTransition<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>(
            ASendReachesOnlyWhatItsTargetNamesState.Run,
            listOf(StateTarget(ASendReachesOnlyWhatItsTargetNamesState.Done)),
            6,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): ASendReachesOnlyWhatItsTargetNamesState? = when (stateId) {
        "done" -> ASendReachesOnlyWhatItsTargetNamesState.Done
        "run" -> ASendReachesOnlyWhatItsTargetNamesState.Run
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: ASendReachesOnlyWhatItsTargetNamesState): String = when (state) {
        is ASendReachesOnlyWhatItsTargetNamesState.Done -> "done"
        is ASendReachesOnlyWhatItsTargetNamesState.Run -> "run"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: ASendReachesOnlyWhatItsTargetNamesState): Int = when (state) {
        is ASendReachesOnlyWhatItsTargetNamesState.Done -> 1
        is ASendReachesOnlyWhatItsTargetNamesState.Run -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): ASendReachesOnlyWhatItsTargetNamesEvent? = when (name) {
        "bare" -> ASendReachesOnlyWhatItsTargetNamesEvent.Bare
        "done.invoke" -> ASendReachesOnlyWhatItsTargetNamesEvent.Done.Invoke
        "error.communication" -> ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication
        "error.execution" -> ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution
        "hello" -> ASendReachesOnlyWhatItsTargetNamesEvent.Hello
        "lost" -> ASendReachesOnlyWhatItsTargetNamesEvent.Lost
        "ping" -> ASendReachesOnlyWhatItsTargetNamesEvent.Ping
        "pong" -> ASendReachesOnlyWhatItsTargetNamesEvent.Pong
        "refused" -> ASendReachesOnlyWhatItsTargetNamesEvent.Refused
        "settle" -> ASendReachesOnlyWhatItsTargetNamesEvent.Settle
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: ASendReachesOnlyWhatItsTargetNamesEvent): String? = when (event) {
        is ASendReachesOnlyWhatItsTargetNamesEvent.Bare -> "bare"
        is ASendReachesOnlyWhatItsTargetNamesEvent.Done.Invoke -> "done.invoke"
        is ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication -> "error.communication"
        is ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution -> "error.execution"
        is ASendReachesOnlyWhatItsTargetNamesEvent.Hello -> "hello"
        is ASendReachesOnlyWhatItsTargetNamesEvent.Lost -> "lost"
        is ASendReachesOnlyWhatItsTargetNamesEvent.Ping -> "ping"
        is ASendReachesOnlyWhatItsTargetNamesEvent.Pong -> "pong"
        is ASendReachesOnlyWhatItsTargetNamesEvent.Refused -> "refused"
        is ASendReachesOnlyWhatItsTargetNamesEvent.Settle -> "settle"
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
            "a_send_reaches_only_what_its_target_names",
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
        // §scxml-6.4: 'obj' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "obj", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'obj' with expr
            try {
                engine.setVariable(sid, "obj", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("{}", "({})")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='obj'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'execErrors' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "execErrors", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'execErrors' with expr
            try {
                engine.setVariable(sid, "execErrors", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='execErrors'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'commErrors' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "commErrors", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'commErrors' with expr
            try {
                engine.setVariable(sid, "commErrors", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='commErrors'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterRefused' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterRefused", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterRefused' with expr
            try {
                engine.setVariable(sid, "afterRefused", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterRefused'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterNobody' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterNobody", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterNobody' with expr
            try {
                engine.setVariable(sid, "afterNobody", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterNobody'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterStranger' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterStranger", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterStranger' with expr
            try {
                engine.setVariable(sid, "afterStranger", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterStranger'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterOrphan' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterOrphan", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterOrphan' with expr
            try {
                engine.setVariable(sid, "afterOrphan", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterOrphan'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'tParent' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "tParent", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'tParent' with expr
            try {
                engine.setVariable(sid, "tParent", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"#_parent\"", "'#_parent'")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='tParent'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterOrphanExpr' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterOrphanExpr", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterOrphanExpr' with expr
            try {
                engine.setVariable(sid, "afterOrphanExpr", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterOrphanExpr'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterOrphanExprLater' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterOrphanExprLater", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterOrphanExprLater' with expr
            try {
                engine.setVariable(sid, "afterOrphanExprLater", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterOrphanExprLater'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'bareArrived' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "bareArrived", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'bareArrived' with expr
            try {
                engine.setVariable(sid, "bareArrived", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='bareArrived'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'pongOk' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "pongOk", ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'pongOk' with expr
            try {
                engine.setVariable(sid, "pongOk", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='pongOk'> expr failed to evaluate")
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
            raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: ASendReachesOnlyWhatItsTargetNamesEvent) {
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
    override fun bindCurrentEvent(event: ASendReachesOnlyWhatItsTargetNamesEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: ASendReachesOnlyWhatItsTargetNamesState, event: ASendReachesOnlyWhatItsTargetNamesEvent?): EnabledTransition<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>? = when (state) {
        is ASendReachesOnlyWhatItsTargetNamesState.Run -> firstEnabledTransitionOfRun(state, event)
        else -> null
    }


    // run's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRun(state: ASendReachesOnlyWhatItsTargetNamesState, event: ASendReachesOnlyWhatItsTargetNamesEvent?): EnabledTransition<ASendReachesOnlyWhatItsTargetNamesState, HistoryId>? = when {
        event is ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution -> TransitionsPart0.transitionRunAt0
        event is ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication -> TransitionsPart0.transitionRunAt1
        event is ASendReachesOnlyWhatItsTargetNamesEvent.Bare -> TransitionsPart0.transitionRunAt2
        event is ASendReachesOnlyWhatItsTargetNamesEvent.Lost -> TransitionsPart0.transitionRunAt3
        event is ASendReachesOnlyWhatItsTargetNamesEvent.Hello -> TransitionsPart0.transitionRunAt4
        event is ASendReachesOnlyWhatItsTargetNamesEvent.Pong -> TransitionsPart0.transitionRunAt5
        event is ASendReachesOnlyWhatItsTargetNamesEvent.Settle -> TransitionsPart0.transitionRunAt6
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:54 :: _machine
    override fun onEntry(state: ASendReachesOnlyWhatItsTargetNamesState, isDefaultEntry: Boolean) {
        when (state) {
            is ASendReachesOnlyWhatItsTargetNamesState.Done -> onEntryOfDone()
            is ASendReachesOnlyWhatItsTargetNamesState.Run -> onEntryOfRun()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:147 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfRun() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:72 :: run :: _state_body
                // W3C SCXML 3.8: Onentry block 1/7
                run {


            if (run send@{
            var paramFailed = false
            // W3C SCXML 6.2 (test199): Unsupported send type raises error.execution
            raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.SEND_TYPE_UNSUPPORTED, "<send type='http://example.invalid/no-such-processor'> names a processor this platform does not support", "__send_2")
            true  // W3C SCXML 5.10: discarded; the block stops below
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
                // W3C SCXML 3.8: Onentry block 2/7
                run {


            if (run send@{
            // W3C SCXML C.1 + 6.4: no invocation of this document is called
            // "nobody", so the target reaches nobody.
            raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_nobody'> names no invocation of this session", "__send_3")
            true  // W3C SCXML 4.9: the error ends the block
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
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
"#_scxml_stranger",
ASendReachesOnlyWhatItsTargetNamesEvent.Lost,
"lost",
                sendData,
0L,
                "__send_4",
                ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> target is not a target", "__send_4")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> target names a session this processor cannot reach", "__send_4")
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


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterStranger", "afterStranger"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 4/7
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_5")
                return@send true
            }
            toParent("lost", sendData)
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
                // W3C SCXML 3.8: Onentry block 5/7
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
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_6")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_6")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_6")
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
                sendId = "__send_6",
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
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_6")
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
ASendReachesOnlyWhatItsTargetNamesEvent.Lost,
"lost",
                sendData,
0L,
                "__send_6",
                ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_6")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_6")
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


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterOrphanExpr", "afterOrphanExpr"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 6/7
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
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_7")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_7")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_7")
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
            // W3C SCXML 6.2.4: a `delay` is a property of the SEND, not of the
            // processor it named. The engine performs the act from its
            // scheduler drain at the deadline, including the W3C SCXML 6.2
            // report for an act nobody performed. W3C SCXML 6.3: it lands in
            // the delayed-send queue under the send id, so a `<cancel>`
            // reaches it and the host never sees the act.
            scheduleHostSend("__send_7", 10000L, hostRequest)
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
ASendReachesOnlyWhatItsTargetNamesEvent.Lost,
"lost",
                sendData,
10000L,
                "__send_7",
                ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_7")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_7")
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


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterOrphanExprLater", "afterOrphanExprLater"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 7/7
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
ASendReachesOnlyWhatItsTargetNamesEvent.Bare,
"bare",
                sendData,
0L,
                "__send_8",
                ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> target is not a target", "__send_8")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> target names a session this processor cannot reach", "__send_8")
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
                }
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("kid", ASendReachesOnlyWhatItsTargetNamesState.Run)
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
    private fun deferStaticInvoke(invokeId: String, state: ASendReachesOnlyWhatItsTargetNamesState) {
        when (invokeId) {
            "kid" -> startInvokeOfRunAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfRunAt0(state: ASendReachesOnlyWhatItsTargetNamesState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "run.${nextInvokeStart("kid")}.kid"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(ASendReachesOnlyWhatItsTargetNamesSceSynthInvokeKidStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("kid", childSM, false, ASendReachesOnlyWhatItsTargetNamesEvent.Done.Invoke, "", generatedInvokeId, "", "a_send_reaches_only_what_its_target_names__sce_synth_invoke__kid", "kid")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:54 :: _machine
    override fun onExit(state: ASendReachesOnlyWhatItsTargetNamesState) {
        when (state) {
            is ASendReachesOnlyWhatItsTargetNamesState.Done -> onExitOfDone()
            is ASendReachesOnlyWhatItsTargetNamesState.Run -> onExitOfRun()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:147 :: done :: _state_body
    }

    private fun onExitOfRun() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:72 :: run :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(ASendReachesOnlyWhatItsTargetNamesState.Run)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("kid")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:54 :: _machine
    override fun executeTransitionContent(source: ASendReachesOnlyWhatItsTargetNamesState, transitionIndex: Int) {
        when (source) {
            is ASendReachesOnlyWhatItsTargetNamesState.Run -> transitionContentOfRun(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfRunAt0() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:121 :: run :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("execErrors", "execErrors"), com.sce.runtime.ScriptSource.lua("_scxml_add(execErrors, 1)", "execErrors + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt1() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:124 :: run :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("commErrors", "commErrors"), com.sce.runtime.ScriptSource.lua("_scxml_add(commErrors, 1)", "commErrors + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt2() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:127 :: run :: _transition_2


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("bareArrived", "bareArrived"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt3() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:130 :: run :: _transition_3


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterNobody", "afterNobody"), com.sce.runtime.ScriptSource.lua("100", "100"))) {
                return
            }
    }

    private fun transitionContentOfRunAt4() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:133 :: run :: _transition_4


            if (run send@{
            var paramFailed = false
            // W3C SCXML 5.6.2: the value of <content expr> is the event's data.
            // "If the evaluation of 'expr' produces an error, the Processor MUST
            // place error.execution in the internal event queue and use the
            // empty string as the value of the <content> element": the message
            // still goes, carrying "", and — like a failing <param> — the error
            // ends the block once it has (§scxml-4.9).
            assertScriptSession()
            val sendData = try {
                val sendContentValue = (scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)"))
                    .evaluateExpr(scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)"), com.sce.runtime.ScriptSource.lua("7", "7"))
                if (sendContentValue != null) valueToJson(sendContentValue) else ""
            } catch (_: Exception) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> contentexpr failed to evaluate", "__send_0")
                paramFailed = true
                valueToJson("")
            }
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("kid", "ping", sendData)) {
                raisePlatformError(ASendReachesOnlyWhatItsTargetNamesEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_kid'> names an invocation that is not running", "__send_0")
                return@send true
            }
            paramFailed
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfRunAt5() {
                // SCE-MAP: a_send_reaches_only_what_its_target_names.scxml:138 :: run :: _transition_5


            var ifCondFailed1 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("(_event.data == 8)", "_event.data === 8")) { ifCondFailed1 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("pongOk", "pongOk"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            }
            if (ifCondFailed1) {
                return
            }


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: send to this session's external queue
            send(ASendReachesOnlyWhatItsTargetNamesEvent.Settle, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }
}
