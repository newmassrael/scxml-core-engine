// SCE-GENERATED — DO NOT EDIT
// source-hash: 61a11c1135bc9b5297b489b5bdeec8ed213e07a866294a88591eded59b857e99
// source: a_bad_invoke_argument_is_reported_once.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_bad_invoke_argument_is_reported_once/a_bad_invoke_argument_is_reported_once.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:42 :: _machine

package com.sce.integration.a_bad_invoke_argument_is_reported_once

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface ABadInvokeArgumentIsReportedOnceState : State {
    data object Done : ABadInvokeArgumentIsReportedOnceState
    data object Run : ABadInvokeArgumentIsReportedOnceState
    data object S0 : ABadInvokeArgumentIsReportedOnceState
    data object S1 : ABadInvokeArgumentIsReportedOnceState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface ABadInvokeArgumentIsReportedOnceEvent : Event {
    data object ChildUp : ABadInvokeArgumentIsReportedOnceEvent
    sealed interface Done : ABadInvokeArgumentIsReportedOnceEvent {
        data object Invoke : Done
    }
    sealed interface Error : ABadInvokeArgumentIsReportedOnceEvent {
        data object Execution : Error
    }
    data object Finish : ABadInvokeArgumentIsReportedOnceEvent
    data object Go : ABadInvokeArgumentIsReportedOnceEvent
}
// --- State Machine (W3C SCXML) ---

class ABadInvokeArgumentIsReportedOnceStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<ABadInvokeArgumentIsReportedOnceState, ABadInvokeArgumentIsReportedOnceEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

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
     * §scxml-5.3: what the `fromLocOk` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `fromLocOk` was assigned a value of another type, or the engine refused.
     */
    fun fromLocOk(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "fromLocOk")

    /**
     * §scxml-5.3: what the `emptyLocLeftOut` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `emptyLocLeftOut` was assigned a value of another type, or the engine refused.
     */
    fun emptyLocLeftOut(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "emptyLocLeftOut")

    /**
     * §scxml-5.3: what the `brokenLeftOut` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `brokenLeftOut` was assigned a value of another type, or the engine refused.
     */
    fun brokenLeftOut(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "brokenLeftOut")

    override val initialState: ABadInvokeArgumentIsReportedOnceState = ABadInvokeArgumentIsReportedOnceState.S0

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
    override fun parentOf(state: ABadInvokeArgumentIsReportedOnceState): ABadInvokeArgumentIsReportedOnceState? = when (state) {
        is ABadInvokeArgumentIsReportedOnceState.S0 -> ABadInvokeArgumentIsReportedOnceState.Run
        is ABadInvokeArgumentIsReportedOnceState.S1 -> ABadInvokeArgumentIsReportedOnceState.Run
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: ABadInvokeArgumentIsReportedOnceState): Boolean = when (state) {
        is ABadInvokeArgumentIsReportedOnceState.Run -> true
        else -> false
    }


    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: ABadInvokeArgumentIsReportedOnceState): Boolean = when (state) {
        is ABadInvokeArgumentIsReportedOnceState.Done -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: ABadInvokeArgumentIsReportedOnceState): List<ABadInvokeArgumentIsReportedOnceState> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: ABadInvokeArgumentIsReportedOnceState): List<EntryTarget<ABadInvokeArgumentIsReportedOnceState, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<ABadInvokeArgumentIsReportedOnceState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val childStates: Map<ABadInvokeArgumentIsReportedOnceState, List<ABadInvokeArgumentIsReportedOnceState>> = LinkedHashMap<ABadInvokeArgumentIsReportedOnceState, List<ABadInvokeArgumentIsReportedOnceState>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<ABadInvokeArgumentIsReportedOnceState, List<ABadInvokeArgumentIsReportedOnceState>>) {
            table[ABadInvokeArgumentIsReportedOnceState.Run] = listOf(ABadInvokeArgumentIsReportedOnceState.S0, ABadInvokeArgumentIsReportedOnceState.S1)
        }


        val initialTargets: Map<ABadInvokeArgumentIsReportedOnceState, List<EntryTarget<ABadInvokeArgumentIsReportedOnceState, HistoryId>>> = LinkedHashMap<ABadInvokeArgumentIsReportedOnceState, List<EntryTarget<ABadInvokeArgumentIsReportedOnceState, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<ABadInvokeArgumentIsReportedOnceState, List<EntryTarget<ABadInvokeArgumentIsReportedOnceState, HistoryId>>>) {
            table[ABadInvokeArgumentIsReportedOnceState.Run] = listOf(StateTarget(ABadInvokeArgumentIsReportedOnceState.S0))
        }


        val documentInitialTargetList: List<EntryTarget<ABadInvokeArgumentIsReportedOnceState, HistoryId>> =
            listOf(StateTarget(ABadInvokeArgumentIsReportedOnceState.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: run's transition 0, as the microstep reads it.
        val transitionRunAt0 = EnabledTransition<ABadInvokeArgumentIsReportedOnceState, HistoryId>(
            ABadInvokeArgumentIsReportedOnceState.Run,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 1, as the microstep reads it.
        val transitionRunAt1 = EnabledTransition<ABadInvokeArgumentIsReportedOnceState, HistoryId>(
            ABadInvokeArgumentIsReportedOnceState.Run,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: run's transition 2, as the microstep reads it.
        val transitionRunAt2 = EnabledTransition<ABadInvokeArgumentIsReportedOnceState, HistoryId>(
            ABadInvokeArgumentIsReportedOnceState.Run,
            listOf(StateTarget(ABadInvokeArgumentIsReportedOnceState.Done)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<ABadInvokeArgumentIsReportedOnceState, HistoryId>(
            ABadInvokeArgumentIsReportedOnceState.S0,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<ABadInvokeArgumentIsReportedOnceState, HistoryId>(
            ABadInvokeArgumentIsReportedOnceState.S0,
            listOf(StateTarget(ABadInvokeArgumentIsReportedOnceState.S1)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): ABadInvokeArgumentIsReportedOnceState? = when (stateId) {
        "done" -> ABadInvokeArgumentIsReportedOnceState.Done
        "run" -> ABadInvokeArgumentIsReportedOnceState.Run
        "s0" -> ABadInvokeArgumentIsReportedOnceState.S0
        "s1" -> ABadInvokeArgumentIsReportedOnceState.S1
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: ABadInvokeArgumentIsReportedOnceState): String = when (state) {
        is ABadInvokeArgumentIsReportedOnceState.Done -> "done"
        is ABadInvokeArgumentIsReportedOnceState.Run -> "run"
        is ABadInvokeArgumentIsReportedOnceState.S0 -> "s0"
        is ABadInvokeArgumentIsReportedOnceState.S1 -> "s1"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: ABadInvokeArgumentIsReportedOnceState): Int = when (state) {
        is ABadInvokeArgumentIsReportedOnceState.Done -> 3
        is ABadInvokeArgumentIsReportedOnceState.Run -> 0
        is ABadInvokeArgumentIsReportedOnceState.S0 -> 1
        is ABadInvokeArgumentIsReportedOnceState.S1 -> 2
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): ABadInvokeArgumentIsReportedOnceEvent? = when (name) {
        "childUp" -> ABadInvokeArgumentIsReportedOnceEvent.ChildUp
        "done.invoke" -> ABadInvokeArgumentIsReportedOnceEvent.Done.Invoke
        "error.execution" -> ABadInvokeArgumentIsReportedOnceEvent.Error.Execution
        "finish" -> ABadInvokeArgumentIsReportedOnceEvent.Finish
        "go" -> ABadInvokeArgumentIsReportedOnceEvent.Go
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: ABadInvokeArgumentIsReportedOnceEvent): String? = when (event) {
        is ABadInvokeArgumentIsReportedOnceEvent.ChildUp -> "childUp"
        is ABadInvokeArgumentIsReportedOnceEvent.Done.Invoke -> "done.invoke"
        is ABadInvokeArgumentIsReportedOnceEvent.Error.Execution -> "error.execution"
        is ABadInvokeArgumentIsReportedOnceEvent.Finish -> "finish"
        is ABadInvokeArgumentIsReportedOnceEvent.Go -> "go"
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
            "a_bad_invoke_argument_is_reported_once",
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
        // §scxml-6.4: 'v' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "v", ABadInvokeArgumentIsReportedOnceEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'v' with expr
            try {
                engine.setVariable(sid, "v", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("7", "7")))
            } catch (e: Exception) {
                raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='v'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'obj' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "obj", ABadInvokeArgumentIsReportedOnceEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'obj' with expr
            try {
                engine.setVariable(sid, "obj", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("{}", "({})")))
            } catch (e: Exception) {
                raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='obj'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'errors' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "errors", ABadInvokeArgumentIsReportedOnceEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'errors' with expr
            try {
                engine.setVariable(sid, "errors", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='errors'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'started' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "started", ABadInvokeArgumentIsReportedOnceEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'started' with expr
            try {
                engine.setVariable(sid, "started", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='started'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'fromLocOk' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "fromLocOk", ABadInvokeArgumentIsReportedOnceEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'fromLocOk' with expr
            try {
                engine.setVariable(sid, "fromLocOk", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='fromLocOk'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'emptyLocLeftOut' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "emptyLocLeftOut", ABadInvokeArgumentIsReportedOnceEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'emptyLocLeftOut' with expr
            try {
                engine.setVariable(sid, "emptyLocLeftOut", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='emptyLocLeftOut'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'brokenLeftOut' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "brokenLeftOut", ABadInvokeArgumentIsReportedOnceEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'brokenLeftOut' with expr
            try {
                engine.setVariable(sid, "brokenLeftOut", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='brokenLeftOut'> expr failed to evaluate")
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
            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: ABadInvokeArgumentIsReportedOnceEvent) {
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
    override fun bindCurrentEvent(event: ABadInvokeArgumentIsReportedOnceEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: ABadInvokeArgumentIsReportedOnceState, event: ABadInvokeArgumentIsReportedOnceEvent?): EnabledTransition<ABadInvokeArgumentIsReportedOnceState, HistoryId>? = when (state) {
        is ABadInvokeArgumentIsReportedOnceState.Run -> firstEnabledTransitionOfRun(state, event)
        is ABadInvokeArgumentIsReportedOnceState.S0 -> firstEnabledTransitionOfS0(state, event)
        else -> null
    }


    // run's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRun(state: ABadInvokeArgumentIsReportedOnceState, event: ABadInvokeArgumentIsReportedOnceEvent?): EnabledTransition<ABadInvokeArgumentIsReportedOnceState, HistoryId>? = when {
        event is ABadInvokeArgumentIsReportedOnceEvent.Error.Execution -> TransitionsPart0.transitionRunAt0
        event is ABadInvokeArgumentIsReportedOnceEvent.ChildUp -> TransitionsPart0.transitionRunAt1
        event is ABadInvokeArgumentIsReportedOnceEvent.Finish -> TransitionsPart0.transitionRunAt2
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: ABadInvokeArgumentIsReportedOnceState, event: ABadInvokeArgumentIsReportedOnceEvent?): EnabledTransition<ABadInvokeArgumentIsReportedOnceState, HistoryId>? = when {
        event is ABadInvokeArgumentIsReportedOnceEvent.ChildUp && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.data.fromLoc == 7)", "_event.data.fromLoc === 7")) -> TransitionsPart0.transitionS0At0
        event is ABadInvokeArgumentIsReportedOnceEvent.Go -> TransitionsPart0.transitionS0At1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:42 :: _machine
    override fun onEntry(state: ABadInvokeArgumentIsReportedOnceState, isDefaultEntry: Boolean) {
        when (state) {
            is ABadInvokeArgumentIsReportedOnceState.Done -> onEntryOfDone()
            is ABadInvokeArgumentIsReportedOnceState.Run -> onEntryOfRun()
            is ABadInvokeArgumentIsReportedOnceState.S0 -> onEntryOfS0()
            is ABadInvokeArgumentIsReportedOnceState.S1 -> onEntryOfS1()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:139 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfRun() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:56 :: run :: _state_body
    }

    private fun onEntryOfS0() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:65 :: s0 :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv1", ABadInvokeArgumentIsReportedOnceState.S0)
    }

    private fun onEntryOfS1() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:105 :: s1 :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv2", ABadInvokeArgumentIsReportedOnceState.S1)
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv3", ABadInvokeArgumentIsReportedOnceState.S1)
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
    private fun deferStaticInvoke(invokeId: String, state: ABadInvokeArgumentIsReportedOnceState) {
        when (invokeId) {
            "inv1" -> startInvokeOfS0At0(state)
            "inv2" -> startInvokeOfS1At0(state)
            "inv3" -> startInvokeOfS1At1(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfS0At0(state: ABadInvokeArgumentIsReportedOnceState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "s0.${nextInvokeStart("inv1")}.inv1"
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
                            invokeParams["fromLoc"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("v", "v"))
                        } catch (_: Exception) {
                            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='fromLoc'> could not be read")
                        }
                        raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='emptyLoc'> names no location")
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["broken"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("obj.missing.deep", "obj.missing.deep"))
                        } catch (_: Exception) {
                            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='broken'> could not be read")
                        }
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["notInChild"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("obj.missing.deep", "obj.missing.deep"))
                        } catch (_: Exception) {
                            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='notInChild'> could not be read")
                        }

                    val childSM = adoptChild(ABadInvokeArgumentIsReportedOnceSceSynthInvokeInv1StateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv1", childSM, false, ABadInvokeArgumentIsReportedOnceEvent.Done.Invoke, "", generatedInvokeId, "", "a_bad_invoke_argument_is_reported_once__sce_synth_invoke__inv1", "inv1")
                }
            }
    }

    private fun startInvokeOfS1At0(state: ABadInvokeArgumentIsReportedOnceState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "s1.${nextInvokeStart("inv2")}.inv2"
                deferInvoke(state, generatedInvokeId) {
                        // W3C SCXML 6.4: the arguments are evaluated when the <invoke>
                        // is executed — at macrostep end, where this deferred body
                        // runs — not when the state was entered.
                        assertScriptSession()
                        val engineInv = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val sidInv = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val invokeParams = mutableMapOf<String, Any?>()
                        if (!(engineInv.hasVariable(sidInv, "undeclaredA") && engineInv.hasVariable(sidInv, "undeclaredB"))) {
                            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> namelist names a location that cannot be read")
                            return@deferInvoke
                        }
                        invokeParams["undeclaredA"] = engineInv.getVariable(sidInv, "undeclaredA")
                        invokeParams["undeclaredB"] = engineInv.getVariable(sidInv, "undeclaredB")

                    val childSM = adoptChild(ABadInvokeArgumentIsReportedOnceSceSynthInvokeInv2StateMachine(), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv2", childSM, false, ABadInvokeArgumentIsReportedOnceEvent.Done.Invoke, "", generatedInvokeId, "", "a_bad_invoke_argument_is_reported_once__sce_synth_invoke__inv2", "inv2")
                }
            }
    }

    private fun startInvokeOfS1At1(state: ABadInvokeArgumentIsReportedOnceState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "s1.${nextInvokeStart("inv3")}.inv3"
                deferInvoke(state, generatedInvokeId) {
                        // W3C SCXML 6.4: the arguments are evaluated when the <invoke>
                        // is executed — at macrostep end, where this deferred body
                        // runs — not when the state was entered.
                        assertScriptSession()
                        val engineInv = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val sidInv = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val invokeParams = mutableMapOf<String, Any?>()
                        if (!(engineInv.hasVariable(sidInv, "obj.missing.deep"))) {
                            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> namelist names a location that cannot be read")
                            return@deferInvoke
                        }
                        invokeParams["obj.missing.deep"] = engineInv.getVariable(sidInv, "obj.missing.deep")
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["alsoBroken"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("obj.missing.deep", "obj.missing.deep"))
                        } catch (_: Exception) {
                            raisePlatformError(ABadInvokeArgumentIsReportedOnceEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='alsoBroken'> could not be read")
                        }

                    val childSM = adoptChild(ABadInvokeArgumentIsReportedOnceSceSynthInvokeInv3StateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv3", childSM, false, ABadInvokeArgumentIsReportedOnceEvent.Done.Invoke, "", generatedInvokeId, "", "a_bad_invoke_argument_is_reported_once__sce_synth_invoke__inv3", "inv3")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:42 :: _machine
    override fun onExit(state: ABadInvokeArgumentIsReportedOnceState) {
        when (state) {
            is ABadInvokeArgumentIsReportedOnceState.Done -> onExitOfDone()
            is ABadInvokeArgumentIsReportedOnceState.Run -> onExitOfRun()
            is ABadInvokeArgumentIsReportedOnceState.S0 -> onExitOfS0()
            is ABadInvokeArgumentIsReportedOnceState.S1 -> onExitOfS1()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:139 :: done :: _state_body
    }

    private fun onExitOfRun() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:56 :: run :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:65 :: s0 :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(ABadInvokeArgumentIsReportedOnceState.S0)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv1")
    }

    private fun onExitOfS1() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:105 :: s1 :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(ABadInvokeArgumentIsReportedOnceState.S1)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv2")
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv3")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:42 :: _machine
    override fun executeTransitionContent(source: ABadInvokeArgumentIsReportedOnceState, transitionIndex: Int) {
        when (source) {
            is ABadInvokeArgumentIsReportedOnceState.Run -> transitionContentOfRun(transitionIndex)
            is ABadInvokeArgumentIsReportedOnceState.S0 -> transitionContentOfS0(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfRunAt0() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:57 :: run :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("errors", "errors"), com.sce.runtime.ScriptSource.lua("_scxml_add(errors, 1)", "errors + 1"))) {
                return
            }
    }

    private fun transitionContentOfRunAt1() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:60 :: run :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("started", "started"), com.sce.runtime.ScriptSource.lua("_scxml_add(started, 1)", "started + 1"))) {
                return
            }
    }

    // The content of `s0`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfS0(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfS0At0()
            else -> {}
        }
    }


    private fun transitionContentOfS0At0() {
                // SCE-MAP: a_bad_invoke_argument_is_reported_once.scxml:92 :: s0 :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("fromLocOk", "fromLocOk"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("started", "started"), com.sce.runtime.ScriptSource.lua("_scxml_add(started, 1)", "started + 1"))) {
                return
            }


            var ifCondFailed1 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("(_event.data.emptyLoc == \"unset\")", "_event.data.emptyLoc === 'unset'")) { ifCondFailed1 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("emptyLocLeftOut", "emptyLocLeftOut"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            }
            if (ifCondFailed1) {
                return
            }


            var ifCondFailed2 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("(_event.data.broken == \"unset\")", "_event.data.broken === 'unset'")) { ifCondFailed2 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("brokenLeftOut", "brokenLeftOut"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            }
            if (ifCondFailed2) {
                return
            }
    }
}
