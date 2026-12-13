// SCE-GENERATED — DO NOT EDIT
// source-hash: a9b3d7b7ea8a5bd6001a98d04817a6efb870e7f83add64eb3bb769017877144d
// source: invoke_param_seeds_declared_child_data.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/invoke_param_seeds_declared_child_data/invoke_param_seeds_declared_child_data.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: invoke_param_seeds_declared_child_data.scxml:84 :: _machine

package com.sce.integration.invoke_param_seeds_declared_child_data

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface InvokeParamSeedsDeclaredChildDataState : State {
    data object FailChildEvaluatedTheExpression : InvokeParamSeedsDeclaredChildDataState
    data object FailDeclaredParamLost : InvokeParamSeedsDeclaredChildDataState
    data object FailInfiniteParamCollapsed : InvokeParamSeedsDeclaredChildDataState
    data object FailInfiniteParamLost : InvokeParamSeedsDeclaredChildDataState
    data object FailNamelistValueLost : InvokeParamSeedsDeclaredChildDataState
    data object FailParentOnlyExprLost : InvokeParamSeedsDeclaredChildDataState
    data object FailShadowSeedLost : InvokeParamSeedsDeclaredChildDataState
    data object FailUnmatchedParamEnteredTheChild : InvokeParamSeedsDeclaredChildDataState
    data object Infinite : InvokeParamSeedsDeclaredChildDataState
    data object NamelistPhase : InvokeParamSeedsDeclaredChildDataState
    data object Pass : InvokeParamSeedsDeclaredChildDataState
    data object Shadowed : InvokeParamSeedsDeclaredChildDataState
    data object SoleName : InvokeParamSeedsDeclaredChildDataState
    data object Unmatched : InvokeParamSeedsDeclaredChildDataState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface InvokeParamSeedsDeclaredChildDataEvent : Event {
    sealed interface Done : InvokeParamSeedsDeclaredChildDataEvent {
        data object Invoke : Done
    }
    sealed interface Error : InvokeParamSeedsDeclaredChildDataEvent {
        data object Execution : Error
    }
    sealed interface Seed : InvokeParamSeedsDeclaredChildDataEvent {
        data object Collapsed : Seed
        data object Leaked : Seed
        data object Missing : Seed
        data object Ok : Seed
        data object Shadowed : Seed
    }
}
// --- State Machine (W3C SCXML) ---

class InvokeParamSeedsDeclaredChildDataStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<InvokeParamSeedsDeclaredChildDataState, InvokeParamSeedsDeclaredChildDataEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `token` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `token` was assigned a value of another type, or the engine refused.
     */
    fun token(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "token")

    /**
     * §scxml-5.3: what the `only_here` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `only_here` was assigned a value of another type, or the engine refused.
     */
    fun onlyHere(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "only_here")

    override val initialState: InvokeParamSeedsDeclaredChildDataState = InvokeParamSeedsDeclaredChildDataState.Shadowed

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
    override fun isFinalState(state: InvokeParamSeedsDeclaredChildDataState): Boolean = when (state) {
        is InvokeParamSeedsDeclaredChildDataState.FailChildEvaluatedTheExpression -> true
        is InvokeParamSeedsDeclaredChildDataState.FailDeclaredParamLost -> true
        is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamCollapsed -> true
        is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamLost -> true
        is InvokeParamSeedsDeclaredChildDataState.FailNamelistValueLost -> true
        is InvokeParamSeedsDeclaredChildDataState.FailParentOnlyExprLost -> true
        is InvokeParamSeedsDeclaredChildDataState.FailShadowSeedLost -> true
        is InvokeParamSeedsDeclaredChildDataState.FailUnmatchedParamEnteredTheChild -> true
        is InvokeParamSeedsDeclaredChildDataState.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<InvokeParamSeedsDeclaredChildDataState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<InvokeParamSeedsDeclaredChildDataState, HistoryId>> =
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.Shadowed))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: infinite's transition 0, as the microstep reads it.
        val transitionInfiniteAt0 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Infinite,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: infinite's transition 1, as the microstep reads it.
        val transitionInfiniteAt1 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Infinite,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamLost)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: infinite's transition 2, as the microstep reads it.
        val transitionInfiniteAt2 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Infinite,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamCollapsed)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: infinite's transition 3, as the microstep reads it.
        val transitionInfiniteAt3 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Infinite,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamLost)),
            3,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: namelistPhase's transition 0, as the microstep reads it.
        val transitionNamelistPhaseAt0 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.NamelistPhase,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.Infinite)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: namelistPhase's transition 1, as the microstep reads it.
        val transitionNamelistPhaseAt1 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.NamelistPhase,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailNamelistValueLost)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: namelistPhase's transition 2, as the microstep reads it.
        val transitionNamelistPhaseAt2 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.NamelistPhase,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailNamelistValueLost)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: shadowed's transition 0, as the microstep reads it.
        val transitionShadowedAt0 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Shadowed,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.SoleName)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: shadowed's transition 1, as the microstep reads it.
        val transitionShadowedAt1 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Shadowed,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailChildEvaluatedTheExpression)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: shadowed's transition 2, as the microstep reads it.
        val transitionShadowedAt2 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Shadowed,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailShadowSeedLost)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: shadowed's transition 3, as the microstep reads it.
        val transitionShadowedAt3 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Shadowed,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailShadowSeedLost)),
            3,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: soleName's transition 0, as the microstep reads it.
        val transitionSoleNameAt0 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.SoleName,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.Unmatched)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: soleName's transition 1, as the microstep reads it.
        val transitionSoleNameAt1 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.SoleName,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailParentOnlyExprLost)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: soleName's transition 2, as the microstep reads it.
        val transitionSoleNameAt2 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.SoleName,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailParentOnlyExprLost)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: unmatched's transition 0, as the microstep reads it.
        val transitionUnmatchedAt0 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Unmatched,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.NamelistPhase)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: unmatched's transition 1, as the microstep reads it.
        val transitionUnmatchedAt1 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Unmatched,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailUnmatchedParamEnteredTheChild)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: unmatched's transition 2, as the microstep reads it.
        val transitionUnmatchedAt2 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Unmatched,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailDeclaredParamLost)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: unmatched's transition 3, as the microstep reads it.
        val transitionUnmatchedAt3 = EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataState.Unmatched,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataState.FailDeclaredParamLost)),
            3,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): InvokeParamSeedsDeclaredChildDataState? = when (stateId) {
        "failChildEvaluatedTheExpression" -> InvokeParamSeedsDeclaredChildDataState.FailChildEvaluatedTheExpression
        "failDeclaredParamLost" -> InvokeParamSeedsDeclaredChildDataState.FailDeclaredParamLost
        "failInfiniteParamCollapsed" -> InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamCollapsed
        "failInfiniteParamLost" -> InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamLost
        "failNamelistValueLost" -> InvokeParamSeedsDeclaredChildDataState.FailNamelistValueLost
        "failParentOnlyExprLost" -> InvokeParamSeedsDeclaredChildDataState.FailParentOnlyExprLost
        "failShadowSeedLost" -> InvokeParamSeedsDeclaredChildDataState.FailShadowSeedLost
        "failUnmatchedParamEnteredTheChild" -> InvokeParamSeedsDeclaredChildDataState.FailUnmatchedParamEnteredTheChild
        "infinite" -> InvokeParamSeedsDeclaredChildDataState.Infinite
        "namelistPhase" -> InvokeParamSeedsDeclaredChildDataState.NamelistPhase
        "pass" -> InvokeParamSeedsDeclaredChildDataState.Pass
        "shadowed" -> InvokeParamSeedsDeclaredChildDataState.Shadowed
        "soleName" -> InvokeParamSeedsDeclaredChildDataState.SoleName
        "unmatched" -> InvokeParamSeedsDeclaredChildDataState.Unmatched
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: InvokeParamSeedsDeclaredChildDataState): String = when (state) {
        is InvokeParamSeedsDeclaredChildDataState.FailChildEvaluatedTheExpression -> "failChildEvaluatedTheExpression"
        is InvokeParamSeedsDeclaredChildDataState.FailDeclaredParamLost -> "failDeclaredParamLost"
        is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamCollapsed -> "failInfiniteParamCollapsed"
        is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamLost -> "failInfiniteParamLost"
        is InvokeParamSeedsDeclaredChildDataState.FailNamelistValueLost -> "failNamelistValueLost"
        is InvokeParamSeedsDeclaredChildDataState.FailParentOnlyExprLost -> "failParentOnlyExprLost"
        is InvokeParamSeedsDeclaredChildDataState.FailShadowSeedLost -> "failShadowSeedLost"
        is InvokeParamSeedsDeclaredChildDataState.FailUnmatchedParamEnteredTheChild -> "failUnmatchedParamEnteredTheChild"
        is InvokeParamSeedsDeclaredChildDataState.Infinite -> "infinite"
        is InvokeParamSeedsDeclaredChildDataState.NamelistPhase -> "namelistPhase"
        is InvokeParamSeedsDeclaredChildDataState.Pass -> "pass"
        is InvokeParamSeedsDeclaredChildDataState.Shadowed -> "shadowed"
        is InvokeParamSeedsDeclaredChildDataState.SoleName -> "soleName"
        is InvokeParamSeedsDeclaredChildDataState.Unmatched -> "unmatched"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: InvokeParamSeedsDeclaredChildDataState): Int = when (state) {
        is InvokeParamSeedsDeclaredChildDataState.FailChildEvaluatedTheExpression -> 6
        is InvokeParamSeedsDeclaredChildDataState.FailDeclaredParamLost -> 10
        is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamCollapsed -> 13
        is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamLost -> 12
        is InvokeParamSeedsDeclaredChildDataState.FailNamelistValueLost -> 11
        is InvokeParamSeedsDeclaredChildDataState.FailParentOnlyExprLost -> 8
        is InvokeParamSeedsDeclaredChildDataState.FailShadowSeedLost -> 7
        is InvokeParamSeedsDeclaredChildDataState.FailUnmatchedParamEnteredTheChild -> 9
        is InvokeParamSeedsDeclaredChildDataState.Infinite -> 4
        is InvokeParamSeedsDeclaredChildDataState.NamelistPhase -> 3
        is InvokeParamSeedsDeclaredChildDataState.Pass -> 5
        is InvokeParamSeedsDeclaredChildDataState.Shadowed -> 0
        is InvokeParamSeedsDeclaredChildDataState.SoleName -> 1
        is InvokeParamSeedsDeclaredChildDataState.Unmatched -> 2
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): InvokeParamSeedsDeclaredChildDataEvent? = when (name) {
        "done.invoke" -> InvokeParamSeedsDeclaredChildDataEvent.Done.Invoke
        "error.execution" -> InvokeParamSeedsDeclaredChildDataEvent.Error.Execution
        "seed.collapsed" -> InvokeParamSeedsDeclaredChildDataEvent.Seed.Collapsed
        "seed.leaked" -> InvokeParamSeedsDeclaredChildDataEvent.Seed.Leaked
        "seed.missing" -> InvokeParamSeedsDeclaredChildDataEvent.Seed.Missing
        "seed.ok" -> InvokeParamSeedsDeclaredChildDataEvent.Seed.Ok
        "seed.shadowed" -> InvokeParamSeedsDeclaredChildDataEvent.Seed.Shadowed
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: InvokeParamSeedsDeclaredChildDataEvent): String? = when (event) {
        is InvokeParamSeedsDeclaredChildDataEvent.Done.Invoke -> "done.invoke"
        is InvokeParamSeedsDeclaredChildDataEvent.Error.Execution -> "error.execution"
        is InvokeParamSeedsDeclaredChildDataEvent.Seed.Collapsed -> "seed.collapsed"
        is InvokeParamSeedsDeclaredChildDataEvent.Seed.Leaked -> "seed.leaked"
        is InvokeParamSeedsDeclaredChildDataEvent.Seed.Missing -> "seed.missing"
        is InvokeParamSeedsDeclaredChildDataEvent.Seed.Ok -> "seed.ok"
        is InvokeParamSeedsDeclaredChildDataEvent.Seed.Shadowed -> "seed.shadowed"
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
            "invoke_param_seeds_declared_child_data",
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
        // §scxml-6.4: 'token' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "token", InvokeParamSeedsDeclaredChildDataEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'token' with expr
            try {
                engine.setVariable(sid, "token", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"parent\"", "'parent'")))
            } catch (e: Exception) {
                raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='token'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'only_here' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "only_here", InvokeParamSeedsDeclaredChildDataEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'only_here' with expr
            try {
                engine.setVariable(sid, "only_here", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"sole\"", "'sole'")))
            } catch (e: Exception) {
                raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='only_here'> expr failed to evaluate")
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
            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: InvokeParamSeedsDeclaredChildDataEvent) {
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
    override fun bindCurrentEvent(event: InvokeParamSeedsDeclaredChildDataEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: InvokeParamSeedsDeclaredChildDataState, event: InvokeParamSeedsDeclaredChildDataEvent?): EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>? = when (state) {
        is InvokeParamSeedsDeclaredChildDataState.Infinite -> firstEnabledTransitionOfInfinite(state, event)
        is InvokeParamSeedsDeclaredChildDataState.NamelistPhase -> firstEnabledTransitionOfNamelistPhase(state, event)
        is InvokeParamSeedsDeclaredChildDataState.Shadowed -> firstEnabledTransitionOfShadowed(state, event)
        is InvokeParamSeedsDeclaredChildDataState.SoleName -> firstEnabledTransitionOfSoleName(state, event)
        is InvokeParamSeedsDeclaredChildDataState.Unmatched -> firstEnabledTransitionOfUnmatched(state, event)
        else -> null
    }


    // infinite's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfInfinite(state: InvokeParamSeedsDeclaredChildDataState, event: InvokeParamSeedsDeclaredChildDataEvent?): EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>? = when {
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Ok -> TransitionsPart0.transitionInfiniteAt0
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Missing -> TransitionsPart0.transitionInfiniteAt1
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Collapsed -> TransitionsPart0.transitionInfiniteAt2
        event is InvokeParamSeedsDeclaredChildDataEvent.Error.Execution -> TransitionsPart0.transitionInfiniteAt3
        else -> null
    }


    // namelistPhase's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfNamelistPhase(state: InvokeParamSeedsDeclaredChildDataState, event: InvokeParamSeedsDeclaredChildDataEvent?): EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>? = when {
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Ok -> TransitionsPart0.transitionNamelistPhaseAt0
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Missing -> TransitionsPart0.transitionNamelistPhaseAt1
        event is InvokeParamSeedsDeclaredChildDataEvent.Error.Execution -> TransitionsPart0.transitionNamelistPhaseAt2
        else -> null
    }


    // shadowed's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfShadowed(state: InvokeParamSeedsDeclaredChildDataState, event: InvokeParamSeedsDeclaredChildDataEvent?): EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>? = when {
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Ok -> TransitionsPart0.transitionShadowedAt0
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Shadowed -> TransitionsPart0.transitionShadowedAt1
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Missing -> TransitionsPart0.transitionShadowedAt2
        event is InvokeParamSeedsDeclaredChildDataEvent.Error.Execution -> TransitionsPart0.transitionShadowedAt3
        else -> null
    }


    // soleName's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfSoleName(state: InvokeParamSeedsDeclaredChildDataState, event: InvokeParamSeedsDeclaredChildDataEvent?): EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>? = when {
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Ok -> TransitionsPart0.transitionSoleNameAt0
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Missing -> TransitionsPart0.transitionSoleNameAt1
        event is InvokeParamSeedsDeclaredChildDataEvent.Error.Execution -> TransitionsPart0.transitionSoleNameAt2
        else -> null
    }


    // unmatched's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfUnmatched(state: InvokeParamSeedsDeclaredChildDataState, event: InvokeParamSeedsDeclaredChildDataEvent?): EnabledTransition<InvokeParamSeedsDeclaredChildDataState, HistoryId>? = when {
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Ok -> TransitionsPart0.transitionUnmatchedAt0
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Leaked -> TransitionsPart0.transitionUnmatchedAt1
        event is InvokeParamSeedsDeclaredChildDataEvent.Seed.Missing -> TransitionsPart0.transitionUnmatchedAt2
        event is InvokeParamSeedsDeclaredChildDataEvent.Error.Execution -> TransitionsPart0.transitionUnmatchedAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:84 :: _machine
    override fun onEntry(state: InvokeParamSeedsDeclaredChildDataState, isDefaultEntry: Boolean) {
        when (state) {
            is InvokeParamSeedsDeclaredChildDataState.FailChildEvaluatedTheExpression -> onEntryOfFailChildEvaluatedTheExpression()
            is InvokeParamSeedsDeclaredChildDataState.FailDeclaredParamLost -> onEntryOfFailDeclaredParamLost()
            is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamCollapsed -> onEntryOfFailInfiniteParamCollapsed()
            is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamLost -> onEntryOfFailInfiniteParamLost()
            is InvokeParamSeedsDeclaredChildDataState.FailNamelistValueLost -> onEntryOfFailNamelistValueLost()
            is InvokeParamSeedsDeclaredChildDataState.FailParentOnlyExprLost -> onEntryOfFailParentOnlyExprLost()
            is InvokeParamSeedsDeclaredChildDataState.FailShadowSeedLost -> onEntryOfFailShadowSeedLost()
            is InvokeParamSeedsDeclaredChildDataState.FailUnmatchedParamEnteredTheChild -> onEntryOfFailUnmatchedParamEnteredTheChild()
            is InvokeParamSeedsDeclaredChildDataState.Infinite -> onEntryOfInfinite()
            is InvokeParamSeedsDeclaredChildDataState.NamelistPhase -> onEntryOfNamelistPhase()
            is InvokeParamSeedsDeclaredChildDataState.Pass -> onEntryOfPass()
            is InvokeParamSeedsDeclaredChildDataState.Shadowed -> onEntryOfShadowed()
            is InvokeParamSeedsDeclaredChildDataState.SoleName -> onEntryOfSoleName()
            is InvokeParamSeedsDeclaredChildDataState.Unmatched -> onEntryOfUnmatched()
        }
    }


    private fun onEntryOfFailChildEvaluatedTheExpression() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:266 :: failChildEvaluatedTheExpression :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailDeclaredParamLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:270 :: failDeclaredParamLost :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailInfiniteParamCollapsed() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:273 :: failInfiniteParamCollapsed :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailInfiniteParamLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:272 :: failInfiniteParamLost :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailNamelistValueLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:271 :: failNamelistValueLost :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailParentOnlyExprLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:268 :: failParentOnlyExprLost :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailShadowSeedLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:267 :: failShadowSeedLost :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailUnmatchedParamEnteredTheChild() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:269 :: failUnmatchedParamEnteredTheChild :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfInfinite() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:235 :: infinite :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv_infinite", InvokeParamSeedsDeclaredChildDataState.Infinite)
    }

    private fun onEntryOfNamelistPhase() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:193 :: namelistPhase :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv_namelist", InvokeParamSeedsDeclaredChildDataState.NamelistPhase)
    }

    private fun onEntryOfPass() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:265 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfShadowed() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:92 :: shadowed :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv_shadow", InvokeParamSeedsDeclaredChildDataState.Shadowed)
    }

    private fun onEntryOfSoleName() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:123 :: soleName :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv_sole", InvokeParamSeedsDeclaredChildDataState.SoleName)
    }

    private fun onEntryOfUnmatched() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:149 :: unmatched :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv_unmatched", InvokeParamSeedsDeclaredChildDataState.Unmatched)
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
    private fun deferStaticInvoke(invokeId: String, state: InvokeParamSeedsDeclaredChildDataState) {
        when (invokeId) {
            "inv_infinite" -> startInvokeOfInfiniteAt0(state)
            "inv_namelist" -> startInvokeOfNamelistPhaseAt0(state)
            "inv_shadow" -> startInvokeOfShadowedAt0(state)
            "inv_sole" -> startInvokeOfSoleNameAt0(state)
            "inv_unmatched" -> startInvokeOfUnmatchedAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfInfiniteAt0(state: InvokeParamSeedsDeclaredChildDataState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "infinite.${nextInvokeStart("inv_infinite")}.inv_infinite"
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
                            invokeParams["seen"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("(1 / 0)", "1/0"))
                        } catch (_: Exception) {
                            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='seen'> could not be read")
                        }

                    val childSM = adoptChild(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvInfiniteStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv_infinite", childSM, false, InvokeParamSeedsDeclaredChildDataEvent.Done.Invoke, "", generatedInvokeId, "", "invoke_param_seeds_declared_child_data__sce_synth_invoke__inv_infinite", "inv_infinite")
                }
            }
    }

    private fun startInvokeOfNamelistPhaseAt0(state: InvokeParamSeedsDeclaredChildDataState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "namelistPhase.${nextInvokeStart("inv_namelist")}.inv_namelist"
                deferInvoke(state, generatedInvokeId) {
                        // W3C SCXML 6.4: the arguments are evaluated when the <invoke>
                        // is executed — at macrostep end, where this deferred body
                        // runs — not when the state was entered.
                        assertScriptSession()
                        val engineInv = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val sidInv = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val invokeParams = mutableMapOf<String, Any?>()
                        if (!(engineInv.hasVariable(sidInv, "token"))) {
                            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> namelist names a location that cannot be read")
                            return@deferInvoke
                        }
                        invokeParams["token"] = engineInv.getVariable(sidInv, "token")

                    val childSM = adoptChild(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvNamelistStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv_namelist", childSM, false, InvokeParamSeedsDeclaredChildDataEvent.Done.Invoke, "", generatedInvokeId, "", "invoke_param_seeds_declared_child_data__sce_synth_invoke__inv_namelist", "inv_namelist")
                }
            }
    }

    private fun startInvokeOfShadowedAt0(state: InvokeParamSeedsDeclaredChildDataState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "shadowed.${nextInvokeStart("inv_shadow")}.inv_shadow"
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
                            invokeParams["seen"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("token", "token"))
                        } catch (_: Exception) {
                            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='seen'> could not be read")
                        }

                    val childSM = adoptChild(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv_shadow", childSM, false, InvokeParamSeedsDeclaredChildDataEvent.Done.Invoke, "", generatedInvokeId, "", "invoke_param_seeds_declared_child_data__sce_synth_invoke__inv_shadow", "inv_shadow")
                }
            }
    }

    private fun startInvokeOfSoleNameAt0(state: InvokeParamSeedsDeclaredChildDataState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "soleName.${nextInvokeStart("inv_sole")}.inv_sole"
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
                            invokeParams["seen"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("only_here", "only_here"))
                        } catch (_: Exception) {
                            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='seen'> could not be read")
                        }

                    val childSM = adoptChild(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvSoleStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv_sole", childSM, false, InvokeParamSeedsDeclaredChildDataEvent.Done.Invoke, "", generatedInvokeId, "", "invoke_param_seeds_declared_child_data__sce_synth_invoke__inv_sole", "inv_sole")
                }
            }
    }

    private fun startInvokeOfUnmatchedAt0(state: InvokeParamSeedsDeclaredChildDataState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "unmatched.${nextInvokeStart("inv_unmatched")}.inv_unmatched"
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
                            invokeParams["declared"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("\"carried\"", "'carried'"))
                        } catch (_: Exception) {
                            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='declared'> could not be read")
                        }
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["nowhere"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("\"leaked\"", "'leaked'"))
                        } catch (_: Exception) {
                            raisePlatformError(InvokeParamSeedsDeclaredChildDataEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='nowhere'> could not be read")
                        }

                    val childSM = adoptChild(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvUnmatchedStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv_unmatched", childSM, false, InvokeParamSeedsDeclaredChildDataEvent.Done.Invoke, "", generatedInvokeId, "", "invoke_param_seeds_declared_child_data__sce_synth_invoke__inv_unmatched", "inv_unmatched")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:84 :: _machine
    override fun onExit(state: InvokeParamSeedsDeclaredChildDataState) {
        when (state) {
            is InvokeParamSeedsDeclaredChildDataState.FailChildEvaluatedTheExpression -> onExitOfFailChildEvaluatedTheExpression()
            is InvokeParamSeedsDeclaredChildDataState.FailDeclaredParamLost -> onExitOfFailDeclaredParamLost()
            is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamCollapsed -> onExitOfFailInfiniteParamCollapsed()
            is InvokeParamSeedsDeclaredChildDataState.FailInfiniteParamLost -> onExitOfFailInfiniteParamLost()
            is InvokeParamSeedsDeclaredChildDataState.FailNamelistValueLost -> onExitOfFailNamelistValueLost()
            is InvokeParamSeedsDeclaredChildDataState.FailParentOnlyExprLost -> onExitOfFailParentOnlyExprLost()
            is InvokeParamSeedsDeclaredChildDataState.FailShadowSeedLost -> onExitOfFailShadowSeedLost()
            is InvokeParamSeedsDeclaredChildDataState.FailUnmatchedParamEnteredTheChild -> onExitOfFailUnmatchedParamEnteredTheChild()
            is InvokeParamSeedsDeclaredChildDataState.Infinite -> onExitOfInfinite()
            is InvokeParamSeedsDeclaredChildDataState.NamelistPhase -> onExitOfNamelistPhase()
            is InvokeParamSeedsDeclaredChildDataState.Pass -> onExitOfPass()
            is InvokeParamSeedsDeclaredChildDataState.Shadowed -> onExitOfShadowed()
            is InvokeParamSeedsDeclaredChildDataState.SoleName -> onExitOfSoleName()
            is InvokeParamSeedsDeclaredChildDataState.Unmatched -> onExitOfUnmatched()
        }
    }


    private fun onExitOfFailChildEvaluatedTheExpression() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:266 :: failChildEvaluatedTheExpression :: _state_body
    }

    private fun onExitOfFailDeclaredParamLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:270 :: failDeclaredParamLost :: _state_body
    }

    private fun onExitOfFailInfiniteParamCollapsed() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:273 :: failInfiniteParamCollapsed :: _state_body
    }

    private fun onExitOfFailInfiniteParamLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:272 :: failInfiniteParamLost :: _state_body
    }

    private fun onExitOfFailNamelistValueLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:271 :: failNamelistValueLost :: _state_body
    }

    private fun onExitOfFailParentOnlyExprLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:268 :: failParentOnlyExprLost :: _state_body
    }

    private fun onExitOfFailShadowSeedLost() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:267 :: failShadowSeedLost :: _state_body
    }

    private fun onExitOfFailUnmatchedParamEnteredTheChild() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:269 :: failUnmatchedParamEnteredTheChild :: _state_body
    }

    private fun onExitOfInfinite() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:235 :: infinite :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(InvokeParamSeedsDeclaredChildDataState.Infinite)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv_infinite")
    }

    private fun onExitOfNamelistPhase() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:193 :: namelistPhase :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(InvokeParamSeedsDeclaredChildDataState.NamelistPhase)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv_namelist")
    }

    private fun onExitOfPass() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:265 :: pass :: _state_body
    }

    private fun onExitOfShadowed() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:92 :: shadowed :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(InvokeParamSeedsDeclaredChildDataState.Shadowed)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv_shadow")
    }

    private fun onExitOfSoleName() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:123 :: soleName :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(InvokeParamSeedsDeclaredChildDataState.SoleName)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv_sole")
    }

    private fun onExitOfUnmatched() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:149 :: unmatched :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(InvokeParamSeedsDeclaredChildDataState.Unmatched)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv_unmatched")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:84 :: _machine
    override fun executeTransitionContent(source: InvokeParamSeedsDeclaredChildDataState, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
