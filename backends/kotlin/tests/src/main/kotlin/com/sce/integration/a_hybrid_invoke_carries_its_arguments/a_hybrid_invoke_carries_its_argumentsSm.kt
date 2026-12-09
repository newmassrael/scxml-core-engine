// SCE-GENERATED — DO NOT EDIT
// source-hash: 7c5ed4658dd0e6b785296d3c9c5b5736e40be15bd60bff7f86e7f7d0542bd240
// source: a_hybrid_invoke_carries_its_arguments.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_hybrid_invoke_carries_its_arguments/a_hybrid_invoke_carries_its_arguments.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:40 :: _machine

package com.sce.integration.a_hybrid_invoke_carries_its_arguments

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface AHybridInvokeCarriesItsArgumentsState : State {
    data object Done : AHybridInvokeCarriesItsArgumentsState
    data object FailRefusedChildStarted : AHybridInvokeCarriesItsArgumentsState
    data object FailWrongChild : AHybridInvokeCarriesItsArgumentsState
    data object NamelistPhase : AHybridInvokeCarriesItsArgumentsState
    data object ParamsPhase : AHybridInvokeCarriesItsArgumentsState
    data object RefusedPhase : AHybridInvokeCarriesItsArgumentsState
    data object Run : AHybridInvokeCarriesItsArgumentsState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface AHybridInvokeCarriesItsArgumentsEvent : Event {
    data object ChildUp : AHybridInvokeCarriesItsArgumentsEvent
    sealed interface Error : AHybridInvokeCarriesItsArgumentsEvent {
        data object Execution : Error
    }
    data object WrongChild : AHybridInvokeCarriesItsArgumentsEvent
}
// --- State Machine (W3C SCXML) ---

class AHybridInvokeCarriesItsArgumentsStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<AHybridInvokeCarriesItsArgumentsState, AHybridInvokeCarriesItsArgumentsEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `pick` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `pick` was assigned a value of another type, or the engine refused.
     */
    fun pick(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "pick")

    /**
     * §scxml-5.3: what the `v` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `v` was assigned a value of another type, or the engine refused.
     */
    fun v(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "v")

    /**
     * §scxml-5.3: what the `seed` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `seed` was assigned a value of another type, or the engine refused.
     */
    fun seed(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "seed")

    /**
     * §scxml-5.3: what the `errors` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `errors` was assigned a value of another type, or the engine refused.
     */
    fun errors(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "errors")

    /**
     * §scxml-5.3: what the `started` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `started` was assigned a value of another type, or the engine refused.
     */
    fun started(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "started")

    /**
     * §scxml-5.3: what the `paramsOk` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `paramsOk` was assigned a value of another type, or the engine refused.
     */
    fun paramsOk(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "paramsOk")

    /**
     * §scxml-5.3: what the `namelistOk` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `namelistOk` was assigned a value of another type, or the engine refused.
     */
    fun namelistOk(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "namelistOk")

    override val initialState: AHybridInvokeCarriesItsArgumentsState = AHybridInvokeCarriesItsArgumentsState.ParamsPhase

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
    override fun parentOf(state: AHybridInvokeCarriesItsArgumentsState): AHybridInvokeCarriesItsArgumentsState? = when (state) {
        is AHybridInvokeCarriesItsArgumentsState.NamelistPhase -> AHybridInvokeCarriesItsArgumentsState.Run
        is AHybridInvokeCarriesItsArgumentsState.ParamsPhase -> AHybridInvokeCarriesItsArgumentsState.Run
        is AHybridInvokeCarriesItsArgumentsState.RefusedPhase -> AHybridInvokeCarriesItsArgumentsState.Run
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: AHybridInvokeCarriesItsArgumentsState): Boolean = when (state) {
        is AHybridInvokeCarriesItsArgumentsState.Run -> true
        else -> false
    }


    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: AHybridInvokeCarriesItsArgumentsState): Boolean = when (state) {
        is AHybridInvokeCarriesItsArgumentsState.Done -> true
        is AHybridInvokeCarriesItsArgumentsState.FailRefusedChildStarted -> true
        is AHybridInvokeCarriesItsArgumentsState.FailWrongChild -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: AHybridInvokeCarriesItsArgumentsState): List<AHybridInvokeCarriesItsArgumentsState> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: AHybridInvokeCarriesItsArgumentsState): List<EntryTarget<AHybridInvokeCarriesItsArgumentsState, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<AHybridInvokeCarriesItsArgumentsState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val childStates: Map<AHybridInvokeCarriesItsArgumentsState, List<AHybridInvokeCarriesItsArgumentsState>> = LinkedHashMap<AHybridInvokeCarriesItsArgumentsState, List<AHybridInvokeCarriesItsArgumentsState>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<AHybridInvokeCarriesItsArgumentsState, List<AHybridInvokeCarriesItsArgumentsState>>) {
            table[AHybridInvokeCarriesItsArgumentsState.Run] = listOf(AHybridInvokeCarriesItsArgumentsState.ParamsPhase, AHybridInvokeCarriesItsArgumentsState.NamelistPhase, AHybridInvokeCarriesItsArgumentsState.RefusedPhase)
        }


        val initialTargets: Map<AHybridInvokeCarriesItsArgumentsState, List<EntryTarget<AHybridInvokeCarriesItsArgumentsState, HistoryId>>> = LinkedHashMap<AHybridInvokeCarriesItsArgumentsState, List<EntryTarget<AHybridInvokeCarriesItsArgumentsState, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<AHybridInvokeCarriesItsArgumentsState, List<EntryTarget<AHybridInvokeCarriesItsArgumentsState, HistoryId>>>) {
            table[AHybridInvokeCarriesItsArgumentsState.Run] = listOf(StateTarget(AHybridInvokeCarriesItsArgumentsState.ParamsPhase))
        }


        val documentInitialTargetList: List<EntryTarget<AHybridInvokeCarriesItsArgumentsState, HistoryId>> =
            listOf(StateTarget(AHybridInvokeCarriesItsArgumentsState.Run))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: namelistPhase's transition 0, as the microstep reads it.
        val transitionNamelistPhaseAt0 = EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>(
            AHybridInvokeCarriesItsArgumentsState.NamelistPhase,
            listOf(StateTarget(AHybridInvokeCarriesItsArgumentsState.RefusedPhase)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: paramsPhase's transition 0, as the microstep reads it.
        val transitionParamsPhaseAt0 = EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>(
            AHybridInvokeCarriesItsArgumentsState.ParamsPhase,
            listOf(StateTarget(AHybridInvokeCarriesItsArgumentsState.NamelistPhase)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: refusedPhase's transition 0, as the microstep reads it.
        val transitionRefusedPhaseAt0 = EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>(
            AHybridInvokeCarriesItsArgumentsState.RefusedPhase,
            listOf(StateTarget(AHybridInvokeCarriesItsArgumentsState.Done)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: refusedPhase's transition 1, as the microstep reads it.
        val transitionRefusedPhaseAt1 = EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>(
            AHybridInvokeCarriesItsArgumentsState.RefusedPhase,
            listOf(StateTarget(AHybridInvokeCarriesItsArgumentsState.FailRefusedChildStarted)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 0, as the microstep reads it.
        val transitionRunAt0 = EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>(
            AHybridInvokeCarriesItsArgumentsState.Run,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 1, as the microstep reads it.
        val transitionRunAt1 = EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>(
            AHybridInvokeCarriesItsArgumentsState.Run,
            listOf(StateTarget(AHybridInvokeCarriesItsArgumentsState.FailWrongChild)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): AHybridInvokeCarriesItsArgumentsState? = when (stateId) {
        "done" -> AHybridInvokeCarriesItsArgumentsState.Done
        "failRefusedChildStarted" -> AHybridInvokeCarriesItsArgumentsState.FailRefusedChildStarted
        "failWrongChild" -> AHybridInvokeCarriesItsArgumentsState.FailWrongChild
        "namelistPhase" -> AHybridInvokeCarriesItsArgumentsState.NamelistPhase
        "paramsPhase" -> AHybridInvokeCarriesItsArgumentsState.ParamsPhase
        "refusedPhase" -> AHybridInvokeCarriesItsArgumentsState.RefusedPhase
        "run" -> AHybridInvokeCarriesItsArgumentsState.Run
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: AHybridInvokeCarriesItsArgumentsState): String = when (state) {
        is AHybridInvokeCarriesItsArgumentsState.Done -> "done"
        is AHybridInvokeCarriesItsArgumentsState.FailRefusedChildStarted -> "failRefusedChildStarted"
        is AHybridInvokeCarriesItsArgumentsState.FailWrongChild -> "failWrongChild"
        is AHybridInvokeCarriesItsArgumentsState.NamelistPhase -> "namelistPhase"
        is AHybridInvokeCarriesItsArgumentsState.ParamsPhase -> "paramsPhase"
        is AHybridInvokeCarriesItsArgumentsState.RefusedPhase -> "refusedPhase"
        is AHybridInvokeCarriesItsArgumentsState.Run -> "run"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: AHybridInvokeCarriesItsArgumentsState): Int = when (state) {
        is AHybridInvokeCarriesItsArgumentsState.Done -> 4
        is AHybridInvokeCarriesItsArgumentsState.FailRefusedChildStarted -> 6
        is AHybridInvokeCarriesItsArgumentsState.FailWrongChild -> 5
        is AHybridInvokeCarriesItsArgumentsState.NamelistPhase -> 2
        is AHybridInvokeCarriesItsArgumentsState.ParamsPhase -> 1
        is AHybridInvokeCarriesItsArgumentsState.RefusedPhase -> 3
        is AHybridInvokeCarriesItsArgumentsState.Run -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): AHybridInvokeCarriesItsArgumentsEvent? = when (name) {
        "childUp" -> AHybridInvokeCarriesItsArgumentsEvent.ChildUp
        "error.execution" -> AHybridInvokeCarriesItsArgumentsEvent.Error.Execution
        "wrongChild" -> AHybridInvokeCarriesItsArgumentsEvent.WrongChild
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: AHybridInvokeCarriesItsArgumentsEvent): String? = when (event) {
        is AHybridInvokeCarriesItsArgumentsEvent.ChildUp -> "childUp"
        is AHybridInvokeCarriesItsArgumentsEvent.Error.Execution -> "error.execution"
        is AHybridInvokeCarriesItsArgumentsEvent.WrongChild -> "wrongChild"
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
            "a_hybrid_invoke_carries_its_arguments",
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
        // §scxml-6.4: 'pick' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "pick", AHybridInvokeCarriesItsArgumentsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'pick' with expr
            try {
                engine.setVariable(sid, "pick", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"file:keeper.scxml\"", "'file:keeper.scxml'")))
            } catch (e: Exception) {
                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='pick'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'v' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "v", AHybridInvokeCarriesItsArgumentsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'v' with expr
            try {
                engine.setVariable(sid, "v", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("7", "7")))
            } catch (e: Exception) {
                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='v'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'seed' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "seed", AHybridInvokeCarriesItsArgumentsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'seed' with expr
            try {
                engine.setVariable(sid, "seed", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("41", "41")))
            } catch (e: Exception) {
                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='seed'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'errors' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "errors", AHybridInvokeCarriesItsArgumentsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'errors' with expr
            try {
                engine.setVariable(sid, "errors", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='errors'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'started' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "started", AHybridInvokeCarriesItsArgumentsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'started' with expr
            try {
                engine.setVariable(sid, "started", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='started'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'paramsOk' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "paramsOk", AHybridInvokeCarriesItsArgumentsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'paramsOk' with expr
            try {
                engine.setVariable(sid, "paramsOk", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='paramsOk'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'namelistOk' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "namelistOk", AHybridInvokeCarriesItsArgumentsEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'namelistOk' with expr
            try {
                engine.setVariable(sid, "namelistOk", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='namelistOk'> expr failed to evaluate")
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
            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: AHybridInvokeCarriesItsArgumentsEvent) {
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
    override fun bindCurrentEvent(event: AHybridInvokeCarriesItsArgumentsEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: AHybridInvokeCarriesItsArgumentsState, event: AHybridInvokeCarriesItsArgumentsEvent?): EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>? = when (state) {
        is AHybridInvokeCarriesItsArgumentsState.NamelistPhase -> firstEnabledTransitionOfNamelistPhase(state, event)
        is AHybridInvokeCarriesItsArgumentsState.ParamsPhase -> firstEnabledTransitionOfParamsPhase(state, event)
        is AHybridInvokeCarriesItsArgumentsState.RefusedPhase -> firstEnabledTransitionOfRefusedPhase(state, event)
        is AHybridInvokeCarriesItsArgumentsState.Run -> firstEnabledTransitionOfRun(state, event)
        else -> null
    }


    // namelistPhase's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfNamelistPhase(state: AHybridInvokeCarriesItsArgumentsState, event: AHybridInvokeCarriesItsArgumentsEvent?): EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>? = when {
        event is AHybridInvokeCarriesItsArgumentsEvent.ChildUp -> TransitionsPart0.transitionNamelistPhaseAt0
        else -> null
    }


    // paramsPhase's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfParamsPhase(state: AHybridInvokeCarriesItsArgumentsState, event: AHybridInvokeCarriesItsArgumentsEvent?): EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>? = when {
        event is AHybridInvokeCarriesItsArgumentsEvent.ChildUp -> TransitionsPart0.transitionParamsPhaseAt0
        else -> null
    }


    // refusedPhase's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRefusedPhase(state: AHybridInvokeCarriesItsArgumentsState, event: AHybridInvokeCarriesItsArgumentsEvent?): EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>? = when {
        event is AHybridInvokeCarriesItsArgumentsEvent.Error.Execution -> TransitionsPart0.transitionRefusedPhaseAt0
        event is AHybridInvokeCarriesItsArgumentsEvent.ChildUp -> TransitionsPart0.transitionRefusedPhaseAt1
        else -> null
    }


    // run's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRun(state: AHybridInvokeCarriesItsArgumentsState, event: AHybridInvokeCarriesItsArgumentsEvent?): EnabledTransition<AHybridInvokeCarriesItsArgumentsState, HistoryId>? = when {
        event is AHybridInvokeCarriesItsArgumentsEvent.Error.Execution -> TransitionsPart0.transitionRunAt0
        event is AHybridInvokeCarriesItsArgumentsEvent.WrongChild -> TransitionsPart0.transitionRunAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:40 :: _machine
    override fun onEntry(state: AHybridInvokeCarriesItsArgumentsState, isDefaultEntry: Boolean) {
        when (state) {
            is AHybridInvokeCarriesItsArgumentsState.Done -> onEntryOfDone()
            is AHybridInvokeCarriesItsArgumentsState.FailRefusedChildStarted -> onEntryOfFailRefusedChildStarted()
            is AHybridInvokeCarriesItsArgumentsState.FailWrongChild -> onEntryOfFailWrongChild()
            is AHybridInvokeCarriesItsArgumentsState.NamelistPhase -> onEntryOfNamelistPhase()
            is AHybridInvokeCarriesItsArgumentsState.ParamsPhase -> onEntryOfParamsPhase()
            is AHybridInvokeCarriesItsArgumentsState.RefusedPhase -> onEntryOfRefusedPhase()
            is AHybridInvokeCarriesItsArgumentsState.Run -> onEntryOfRun()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:100 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailRefusedChildStarted() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:102 :: failRefusedChildStarted :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailWrongChild() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:101 :: failWrongChild :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfNamelistPhase() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:76 :: namelistPhase :: _state_body
                // W3C SCXML 6.4: Defer the hybrid invoke until macrostep end. `deferStaticInvoke`
                // starts it — for entering the state and for a restore alike, so the two
                // cannot start it differently.
                deferStaticInvoke("_invoke_1", AHybridInvokeCarriesItsArgumentsState.NamelistPhase)
    }

    private fun onEntryOfParamsPhase() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:60 :: paramsPhase :: _state_body
                // W3C SCXML 6.4: Defer the hybrid invoke until macrostep end. `deferStaticInvoke`
                // starts it — for entering the state and for a restore alike, so the two
                // cannot start it differently.
                deferStaticInvoke("_invoke_0", AHybridInvokeCarriesItsArgumentsState.ParamsPhase)
    }

    private fun onEntryOfRefusedPhase() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:87 :: refusedPhase :: _state_body
                // W3C SCXML 6.4: Defer the hybrid invoke until macrostep end. `deferStaticInvoke`
                // starts it — for entering the state and for a restore alike, so the two
                // cannot start it differently.
                deferStaticInvoke("_invoke_2", AHybridInvokeCarriesItsArgumentsState.RefusedPhase)
    }

    private fun onEntryOfRun() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:54 :: run :: _state_body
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
    private fun deferStaticInvoke(invokeId: String, state: AHybridInvokeCarriesItsArgumentsState) {
        when (invokeId) {
            "_invoke_1" -> startInvokeOfNamelistPhaseAt0(state)
            "_invoke_0" -> startInvokeOfParamsPhaseAt0(state)
            "_invoke_2" -> startInvokeOfRefusedPhaseAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfNamelistPhaseAt0(state: AHybridInvokeCarriesItsArgumentsState) {
                // W3C SCXML 6.4: Hybrid invoke — runtime expression evaluation + dynamic child
                // C++ parity: StateMachine::createFromSCXMLString() / FileLoadingHelper::loadScxmlFile()
                run {
                    // docs/adr/0045: the platform part of the id is the number of
                    // this start, so the id comes from the tree alone.
                    val generatedInvokeId = "namelistPhase.${nextInvokeStart("_invoke_1")}._invoke_1"
                    deferInvoke(state, generatedInvokeId) {
                        assertScriptSession()
                        val eng = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        try {
                            // W3C SCXML 6.4.3: Evaluate srcexpr → file path → load SCXML → create child.
                            // The evaluation is its own try: the clause it answers is
                            // "the expression could not be evaluated", and until this
                            // split that fact shared a catch — and a wording — with
                            // "the child could not be started". A `null` result took
                            // neither path and returned silently.
                            val filePath = try {
                                eng.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("pick", "pick"))?.toString()
                            } catch (_: Exception) {
                                null
                            }
                            if (filePath == null) {
                                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke srcexpr='pick'> could not be evaluated")
                                return@deferInvoke
                            }
                            // §scxml-6.4 + SCE_ACCEPTED_SUBSET.md §2.13: the value
                            // chooses among the declared candidates, matched on the
                            // document stem so `file:x.scxml` and `./x.scxml` name
                            // one child. `startInvoke` takes a star-projected
                            // machine, so only the construction differs here.
                            // docs/adr/0045: each candidate takes its id where it
                            // is built, before it is handed an argument.
                            val __sceSelected = DocumentStem.of(filePath)
                            val childSM = when (__sceSelected) {
                                "keeper" -> adoptChild(KeeperStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                                "bare" -> adoptChild(BareStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                                else -> {
                                    // The failure the Interpreter reports when a
                                    // document will not load: nothing to create.
                                    raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.INVOKE_SRC_NOT_FOUND, "<invoke srcexpr='pick'> evaluated to a document it did not declare")
                                    return@deferInvoke
                                }
                            }
                        // W3C SCXML 6.4: the arguments are evaluated when the <invoke>
                        // is executed — at macrostep end, where this deferred body
                        // runs — not when the state was entered.
                        assertScriptSession()
                        val engineInv = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val sidInv = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val invokeParams = mutableMapOf<String, Any?>()
                        if (!(engineInv.hasVariable(sidInv, "seed"))) {
                            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> namelist names a location that cannot be read")
                            return@deferInvoke
                        }
                        invokeParams["seed"] = engineInv.getVariable(sidInv, "seed")

                            setInvokeParams(childSM, invokeParams)
                            startInvoke("_invoke_1", childSM, false, null, "", generatedInvokeId, __sceSelected, __sceSelected, "_invoke_1")
                        } catch (_: Exception) {
                            // W3C SCXML 6.4: the child could not be started. Evaluation
                            // failure no longer reaches here — it has its own raise above,
                            // under the one wording every emitter uses for that fact.
                            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.INVOKE_CHILD_INIT_FAILED, "<invoke> could not start a child")
                        }
                    }
                }
    }

    private fun startInvokeOfParamsPhaseAt0(state: AHybridInvokeCarriesItsArgumentsState) {
                // W3C SCXML 6.4: Hybrid invoke — runtime expression evaluation + dynamic child
                // C++ parity: StateMachine::createFromSCXMLString() / FileLoadingHelper::loadScxmlFile()
                run {
                    // docs/adr/0045: the platform part of the id is the number of
                    // this start, so the id comes from the tree alone.
                    val generatedInvokeId = "paramsPhase.${nextInvokeStart("_invoke_0")}._invoke_0"
                    deferInvoke(state, generatedInvokeId) {
                        assertScriptSession()
                        val eng = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        try {
                            // W3C SCXML 6.4.3: Evaluate srcexpr → file path → load SCXML → create child.
                            // The evaluation is its own try: the clause it answers is
                            // "the expression could not be evaluated", and until this
                            // split that fact shared a catch — and a wording — with
                            // "the child could not be started". A `null` result took
                            // neither path and returned silently.
                            val filePath = try {
                                eng.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("pick", "pick"))?.toString()
                            } catch (_: Exception) {
                                null
                            }
                            if (filePath == null) {
                                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke srcexpr='pick'> could not be evaluated")
                                return@deferInvoke
                            }
                            // §scxml-6.4 + SCE_ACCEPTED_SUBSET.md §2.13: the value
                            // chooses among the declared candidates, matched on the
                            // document stem so `file:x.scxml` and `./x.scxml` name
                            // one child. `startInvoke` takes a star-projected
                            // machine, so only the construction differs here.
                            // docs/adr/0045: each candidate takes its id where it
                            // is built, before it is handed an argument.
                            val __sceSelected = DocumentStem.of(filePath)
                            val childSM = when (__sceSelected) {
                                "keeper" -> adoptChild(KeeperStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                                "bare" -> adoptChild(BareStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                                else -> {
                                    // The failure the Interpreter reports when a
                                    // document will not load: nothing to create.
                                    raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.INVOKE_SRC_NOT_FOUND, "<invoke srcexpr='pick'> evaluated to a document it did not declare")
                                    return@deferInvoke
                                }
                            }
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
                            invokeParams["seed"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("_scxml_add(seed, 1)", "seed + 1"))
                        } catch (_: Exception) {
                            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='seed'> could not be read")
                        }
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["fromLoc"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("v", "v"))
                        } catch (_: Exception) {
                            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='fromLoc'> could not be read")
                        }
                        raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='emptyLoc'> names no location")
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["nowhere"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("\"leaked\"", "'leaked'"))
                        } catch (_: Exception) {
                            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='nowhere'> could not be read")
                        }

                            setInvokeParams(childSM, invokeParams)
                            startInvoke("_invoke_0", childSM, false, null, "", generatedInvokeId, __sceSelected, __sceSelected, "_invoke_0")
                        } catch (_: Exception) {
                            // W3C SCXML 6.4: the child could not be started. Evaluation
                            // failure no longer reaches here — it has its own raise above,
                            // under the one wording every emitter uses for that fact.
                            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.INVOKE_CHILD_INIT_FAILED, "<invoke> could not start a child")
                        }
                    }
                }
    }

    private fun startInvokeOfRefusedPhaseAt0(state: AHybridInvokeCarriesItsArgumentsState) {
                // W3C SCXML 6.4: Hybrid invoke — runtime expression evaluation + dynamic child
                // C++ parity: StateMachine::createFromSCXMLString() / FileLoadingHelper::loadScxmlFile()
                run {
                    // docs/adr/0045: the platform part of the id is the number of
                    // this start, so the id comes from the tree alone.
                    val generatedInvokeId = "refusedPhase.${nextInvokeStart("_invoke_2")}._invoke_2"
                    deferInvoke(state, generatedInvokeId) {
                        assertScriptSession()
                        val eng = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        try {
                            // W3C SCXML 6.4.3: Evaluate srcexpr → file path → load SCXML → create child.
                            // The evaluation is its own try: the clause it answers is
                            // "the expression could not be evaluated", and until this
                            // split that fact shared a catch — and a wording — with
                            // "the child could not be started". A `null` result took
                            // neither path and returned silently.
                            val filePath = try {
                                eng.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("pick", "pick"))?.toString()
                            } catch (_: Exception) {
                                null
                            }
                            if (filePath == null) {
                                raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke srcexpr='pick'> could not be evaluated")
                                return@deferInvoke
                            }
                            // §scxml-6.4 + SCE_ACCEPTED_SUBSET.md §2.13: the value
                            // chooses among the declared candidates, matched on the
                            // document stem so `file:x.scxml` and `./x.scxml` name
                            // one child. `startInvoke` takes a star-projected
                            // machine, so only the construction differs here.
                            // docs/adr/0045: each candidate takes its id where it
                            // is built, before it is handed an argument.
                            val __sceSelected = DocumentStem.of(filePath)
                            val childSM = when (__sceSelected) {
                                "keeper" -> adoptChild(KeeperStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                                "bare" -> adoptChild(BareStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                                else -> {
                                    // The failure the Interpreter reports when a
                                    // document will not load: nothing to create.
                                    raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.INVOKE_SRC_NOT_FOUND, "<invoke srcexpr='pick'> evaluated to a document it did not declare")
                                    return@deferInvoke
                                }
                            }
                        // W3C SCXML 6.4: the arguments are evaluated when the <invoke>
                        // is executed — at macrostep end, where this deferred body
                        // runs — not when the state was entered.
                        assertScriptSession()
                        val engineInv = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val sidInv = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val invokeParams = mutableMapOf<String, Any?>()
                        if (!(engineInv.hasVariable(sidInv, "undeclaredA"))) {
                            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> namelist names a location that cannot be read")
                            return@deferInvoke
                        }
                        invokeParams["undeclaredA"] = engineInv.getVariable(sidInv, "undeclaredA")
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["seed"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("seed", "seed"))
                        } catch (_: Exception) {
                            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='seed'> could not be read")
                        }

                            setInvokeParams(childSM, invokeParams)
                            startInvoke("_invoke_2", childSM, false, null, "", generatedInvokeId, __sceSelected, __sceSelected, "_invoke_2")
                        } catch (_: Exception) {
                            // W3C SCXML 6.4: the child could not be started. Evaluation
                            // failure no longer reaches here — it has its own raise above,
                            // under the one wording every emitter uses for that fact.
                            raisePlatformError(AHybridInvokeCarriesItsArgumentsEvent.Error.Execution, ErrorReason.INVOKE_CHILD_INIT_FAILED, "<invoke> could not start a child")
                        }
                    }
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:40 :: _machine
    override fun onExit(state: AHybridInvokeCarriesItsArgumentsState) {
        when (state) {
            is AHybridInvokeCarriesItsArgumentsState.Done -> onExitOfDone()
            is AHybridInvokeCarriesItsArgumentsState.FailRefusedChildStarted -> onExitOfFailRefusedChildStarted()
            is AHybridInvokeCarriesItsArgumentsState.FailWrongChild -> onExitOfFailWrongChild()
            is AHybridInvokeCarriesItsArgumentsState.NamelistPhase -> onExitOfNamelistPhase()
            is AHybridInvokeCarriesItsArgumentsState.ParamsPhase -> onExitOfParamsPhase()
            is AHybridInvokeCarriesItsArgumentsState.RefusedPhase -> onExitOfRefusedPhase()
            is AHybridInvokeCarriesItsArgumentsState.Run -> onExitOfRun()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:100 :: done :: _state_body
    }

    private fun onExitOfFailRefusedChildStarted() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:102 :: failRefusedChildStarted :: _state_body
    }

    private fun onExitOfFailWrongChild() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:101 :: failWrongChild :: _state_body
    }

    private fun onExitOfNamelistPhase() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:76 :: namelistPhase :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(AHybridInvokeCarriesItsArgumentsState.NamelistPhase)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("_invoke_1")
    }

    private fun onExitOfParamsPhase() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:60 :: paramsPhase :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(AHybridInvokeCarriesItsArgumentsState.ParamsPhase)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("_invoke_0")
    }

    private fun onExitOfRefusedPhase() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:87 :: refusedPhase :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(AHybridInvokeCarriesItsArgumentsState.RefusedPhase)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("_invoke_2")
    }

    private fun onExitOfRun() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:54 :: run :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:40 :: _machine
    override fun executeTransitionContent(source: AHybridInvokeCarriesItsArgumentsState, transitionIndex: Int) {
        when (source) {
            is AHybridInvokeCarriesItsArgumentsState.NamelistPhase -> transitionContentOfNamelistPhase(transitionIndex)
            is AHybridInvokeCarriesItsArgumentsState.ParamsPhase -> transitionContentOfParamsPhase(transitionIndex)
            is AHybridInvokeCarriesItsArgumentsState.RefusedPhase -> transitionContentOfRefusedPhase(transitionIndex)
            is AHybridInvokeCarriesItsArgumentsState.Run -> transitionContentOfRun(transitionIndex)
            else -> {}
        }
    }


    // The content of `namelistPhase`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfNamelistPhase(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfNamelistPhaseAt0()
            else -> {}
        }
    }


    private fun transitionContentOfNamelistPhaseAt0() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:79 :: namelistPhase :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("started", "started"), com.sce.runtime.ScriptSource.lua("_scxml_add(started, 1)", "started + 1"))) {
                return
            }


            var ifCondFailed2 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("(((_event.data.seed == 41) and (_event.data.fromLoc == \"unset\")) and (_event.data.leak == \"undefined\"))", "_event.data.seed === 41 && _event.data.fromLoc === 'unset' && _event.data.leak === 'undefined'")) { ifCondFailed2 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("namelistOk", "namelistOk"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            }
            if (ifCondFailed2) {
                return
            }
    }

    // The content of `paramsPhase`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfParamsPhase(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfParamsPhaseAt0()
            else -> {}
        }
    }


    private fun transitionContentOfParamsPhaseAt0() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:68 :: paramsPhase :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("started", "started"), com.sce.runtime.ScriptSource.lua("_scxml_add(started, 1)", "started + 1"))) {
                return
            }


            var ifCondFailed1 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("((((_event.data.seed == 42) and (_event.data.fromLoc == 7)) and (_event.data.emptyLoc == \"unset\")) and (_event.data.leak == \"undefined\"))", "_event.data.seed === 42 && _event.data.fromLoc === 7 && _event.data.emptyLoc === 'unset' && _event.data.leak === 'undefined'")) { ifCondFailed1 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("paramsOk", "paramsOk"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            }
            if (ifCondFailed1) {
                return
            }
    }

    // The content of `refusedPhase`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfRefusedPhase(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfRefusedPhaseAt0()
            else -> {}
        }
    }


    private fun transitionContentOfRefusedPhaseAt0() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:93 :: refusedPhase :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("errors", "errors"), com.sce.runtime.ScriptSource.lua("_scxml_add(errors, 1)", "errors + 1"))) {
                return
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
            else -> {}
        }
    }


    private fun transitionContentOfRunAt0() {
                // SCE-MAP: a_hybrid_invoke_carries_its_arguments.scxml:55 :: run :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("errors", "errors"), com.sce.runtime.ScriptSource.lua("_scxml_add(errors, 1)", "errors + 1"))) {
                return
            }
    }
}
