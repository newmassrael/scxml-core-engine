// SCE-GENERATED — DO NOT EDIT
// source-hash: b0ef9e173278564420c2e6be5ad06d376c615a4162d9ec67007ff7e1f2e21834
// source: an_error_ends_the_block_it_was_raised_in.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/an_error_ends_the_block_it_was_raised_in/an_error_ends_the_block_it_was_raised_in.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:42 :: _machine

package com.sce.integration.an_error_ends_the_block_it_was_raised_in

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface AnErrorEndsTheBlockItWasRaisedInState : State {
    data object Done : AnErrorEndsTheBlockItWasRaisedInState
    data object P : AnErrorEndsTheBlockItWasRaisedInState
    data object Q : AnErrorEndsTheBlockItWasRaisedInState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface AnErrorEndsTheBlockItWasRaisedInEvent : Event {
    sealed interface Error : AnErrorEndsTheBlockItWasRaisedInEvent {
        data object Execution : Error
    }
    data object Finish : AnErrorEndsTheBlockItWasRaisedInEvent
    data object T : AnErrorEndsTheBlockItWasRaisedInEvent
}
// --- State Machine (W3C SCXML) ---

class AnErrorEndsTheBlockItWasRaisedInStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<AnErrorEndsTheBlockItWasRaisedInState, AnErrorEndsTheBlockItWasRaisedInEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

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
     * §scxml-5.3: what the `afterAssign` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterAssign` was assigned a value of another type, or the engine refused.
     */
    fun afterAssign(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterAssign")

    /**
     * §scxml-5.3: what the `afterScript` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterScript` was assigned a value of another type, or the engine refused.
     */
    fun afterScript(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterScript")

    /**
     * §scxml-5.3: what the `afterLog` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterLog` was assigned a value of another type, or the engine refused.
     */
    fun afterLog(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterLog")

    /**
     * §scxml-5.3: what the `afterCancel` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterCancel` was assigned a value of another type, or the engine refused.
     */
    fun afterCancel(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterCancel")

    /**
     * §scxml-5.3: what the `afterIfInner` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterIfInner` was assigned a value of another type, or the engine refused.
     */
    fun afterIfInner(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterIfInner")

    /**
     * §scxml-5.3: what the `afterIf` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterIf` was assigned a value of another type, or the engine refused.
     */
    fun afterIf(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterIf")

    /**
     * §scxml-5.3: what the `ifThen` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `ifThen` was assigned a value of another type, or the engine refused.
     */
    fun ifThen(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "ifThen")

    /**
     * §scxml-5.3: what the `ifElse` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `ifElse` was assigned a value of another type, or the engine refused.
     */
    fun ifElse(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "ifElse")

    /**
     * §scxml-5.3: what the `afterIfCond` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterIfCond` was assigned a value of another type, or the engine refused.
     */
    fun afterIfCond(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterIfCond")

    /**
     * §scxml-5.3: what the `elseifThen` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `elseifThen` was assigned a value of another type, or the engine refused.
     */
    fun elseifThen(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "elseifThen")

    /**
     * §scxml-5.3: what the `elseifElse` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `elseifElse` was assigned a value of another type, or the engine refused.
     */
    fun elseifElse(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "elseifElse")

    /**
     * §scxml-5.3: what the `afterElseifCond` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterElseifCond` was assigned a value of another type, or the engine refused.
     */
    fun afterElseifCond(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterElseifCond")

    /**
     * §scxml-5.3: what the `afterNestedIf` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterNestedIf` was assigned a value of another type, or the engine refused.
     */
    fun afterNestedIf(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterNestedIf")

    /**
     * §scxml-5.3: what the `afterOuterIf` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterOuterIf` was assigned a value of another type, or the engine refused.
     */
    fun afterOuterIf(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterOuterIf")

    /**
     * §scxml-5.3: what the `afterSingle` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterSingle` was assigned a value of another type, or the engine refused.
     */
    fun afterSingle(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterSingle")

    /**
     * §scxml-5.3: what the `afterTrans` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `afterTrans` was assigned a value of another type, or the engine refused.
     */
    fun afterTrans(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "afterTrans")

    /**
     * §scxml-5.3: what the `initRan` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `initRan` was assigned a value of another type, or the engine refused.
     */
    fun initRan(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "initRan")

    /**
     * §scxml-5.3: what the `pairs` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `pairs` was assigned a value of another type, or the engine refused.
     */
    fun pairs(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "pairs")

    /**
     * §scxml-5.3: what the `sum` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `sum` was assigned a value of another type, or the engine refused.
     */
    fun sum(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "sum")

    /**
     * §scxml-5.3: what the `outer` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `outer` was assigned a value of another type, or the engine refused.
     *
     * The value as JSON text, serialised by the engine's own `JSON.stringify`
     * (§scxml-B-2) so the key order is the document's.
     */
    fun outer(): String? =
        com.sce.runtime.DatamodelRead.readJson(scriptEngine, scriptSessionId, "outer")

    /**
     * §scxml-5.3: what the `inner` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `inner` was assigned a value of another type, or the engine refused.
     *
     * The value as JSON text, serialised by the engine's own `JSON.stringify`
     * (§scxml-B-2) so the key order is the document's.
     */
    fun inner(): String? =
        com.sce.runtime.DatamodelRead.readJson(scriptEngine, scriptSessionId, "inner")

    /**
     * §scxml-5.3: what the `o` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `o` was assigned a value of another type, or the engine refused.
     */
    fun o(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "o")

    /**
     * §scxml-5.3: what the `i` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `i` was assigned a value of another type, or the engine refused.
     */
    fun i(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "i")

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

    override val initialState: AnErrorEndsTheBlockItWasRaisedInState = AnErrorEndsTheBlockItWasRaisedInState.Q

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
    override fun parentOf(state: AnErrorEndsTheBlockItWasRaisedInState): AnErrorEndsTheBlockItWasRaisedInState? = when (state) {
        is AnErrorEndsTheBlockItWasRaisedInState.Q -> AnErrorEndsTheBlockItWasRaisedInState.P
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: AnErrorEndsTheBlockItWasRaisedInState): Boolean = when (state) {
        is AnErrorEndsTheBlockItWasRaisedInState.P -> true
        else -> false
    }


    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: AnErrorEndsTheBlockItWasRaisedInState): Boolean = when (state) {
        is AnErrorEndsTheBlockItWasRaisedInState.Done -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: AnErrorEndsTheBlockItWasRaisedInState): List<AnErrorEndsTheBlockItWasRaisedInState> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: AnErrorEndsTheBlockItWasRaisedInState): List<EntryTarget<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val childStates: Map<AnErrorEndsTheBlockItWasRaisedInState, List<AnErrorEndsTheBlockItWasRaisedInState>> = LinkedHashMap<AnErrorEndsTheBlockItWasRaisedInState, List<AnErrorEndsTheBlockItWasRaisedInState>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<AnErrorEndsTheBlockItWasRaisedInState, List<AnErrorEndsTheBlockItWasRaisedInState>>) {
            table[AnErrorEndsTheBlockItWasRaisedInState.P] = listOf(AnErrorEndsTheBlockItWasRaisedInState.Q)
        }


        val initialTargets: Map<AnErrorEndsTheBlockItWasRaisedInState, List<EntryTarget<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>>> = LinkedHashMap<AnErrorEndsTheBlockItWasRaisedInState, List<EntryTarget<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<AnErrorEndsTheBlockItWasRaisedInState, List<EntryTarget<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>>>) {
            table[AnErrorEndsTheBlockItWasRaisedInState.P] = listOf(StateTarget(AnErrorEndsTheBlockItWasRaisedInState.Q))
        }


        val documentInitialTargetList: List<EntryTarget<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>> =
            listOf(StateTarget(AnErrorEndsTheBlockItWasRaisedInState.P))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: p's transition 0, as the microstep reads it.
        val transitionPAt0 = EnabledTransition<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>(
            AnErrorEndsTheBlockItWasRaisedInState.P,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: p's transition 1, as the microstep reads it.
        val transitionPAt1 = EnabledTransition<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>(
            AnErrorEndsTheBlockItWasRaisedInState.P,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: p's transition 2, as the microstep reads it.
        val transitionPAt2 = EnabledTransition<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>(
            AnErrorEndsTheBlockItWasRaisedInState.P,
            listOf(StateTarget(AnErrorEndsTheBlockItWasRaisedInState.Done)),
            2,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): AnErrorEndsTheBlockItWasRaisedInState? = when (stateId) {
        "done" -> AnErrorEndsTheBlockItWasRaisedInState.Done
        "p" -> AnErrorEndsTheBlockItWasRaisedInState.P
        "q" -> AnErrorEndsTheBlockItWasRaisedInState.Q
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: AnErrorEndsTheBlockItWasRaisedInState): String = when (state) {
        is AnErrorEndsTheBlockItWasRaisedInState.Done -> "done"
        is AnErrorEndsTheBlockItWasRaisedInState.P -> "p"
        is AnErrorEndsTheBlockItWasRaisedInState.Q -> "q"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: AnErrorEndsTheBlockItWasRaisedInState): Int = when (state) {
        is AnErrorEndsTheBlockItWasRaisedInState.Done -> 2
        is AnErrorEndsTheBlockItWasRaisedInState.P -> 0
        is AnErrorEndsTheBlockItWasRaisedInState.Q -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): AnErrorEndsTheBlockItWasRaisedInEvent? = when (name) {
        "error.execution" -> AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution
        "finish" -> AnErrorEndsTheBlockItWasRaisedInEvent.Finish
        "t" -> AnErrorEndsTheBlockItWasRaisedInEvent.T
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: AnErrorEndsTheBlockItWasRaisedInEvent): String? = when (event) {
        is AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution -> "error.execution"
        is AnErrorEndsTheBlockItWasRaisedInEvent.Finish -> "finish"
        is AnErrorEndsTheBlockItWasRaisedInEvent.T -> "t"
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
            "an_error_ends_the_block_it_was_raised_in",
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
        // §scxml-6.4: 'errors' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "errors", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'errors' with expr
            try {
                engine.setVariable(sid, "errors", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='errors'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterAssign' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterAssign", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterAssign' with expr
            try {
                engine.setVariable(sid, "afterAssign", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterAssign'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterScript' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterScript", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterScript' with expr
            try {
                engine.setVariable(sid, "afterScript", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterScript'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterLog' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterLog", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterLog' with expr
            try {
                engine.setVariable(sid, "afterLog", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterLog'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterCancel' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterCancel", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterCancel' with expr
            try {
                engine.setVariable(sid, "afterCancel", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterCancel'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterIfInner' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterIfInner", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterIfInner' with expr
            try {
                engine.setVariable(sid, "afterIfInner", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterIfInner'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterIf' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterIf", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterIf' with expr
            try {
                engine.setVariable(sid, "afterIf", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterIf'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'ifThen' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "ifThen", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'ifThen' with expr
            try {
                engine.setVariable(sid, "ifThen", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='ifThen'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'ifElse' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "ifElse", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'ifElse' with expr
            try {
                engine.setVariable(sid, "ifElse", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='ifElse'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterIfCond' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterIfCond", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterIfCond' with expr
            try {
                engine.setVariable(sid, "afterIfCond", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterIfCond'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'elseifThen' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "elseifThen", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'elseifThen' with expr
            try {
                engine.setVariable(sid, "elseifThen", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='elseifThen'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'elseifElse' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "elseifElse", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'elseifElse' with expr
            try {
                engine.setVariable(sid, "elseifElse", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='elseifElse'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterElseifCond' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterElseifCond", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterElseifCond' with expr
            try {
                engine.setVariable(sid, "afterElseifCond", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterElseifCond'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterNestedIf' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterNestedIf", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterNestedIf' with expr
            try {
                engine.setVariable(sid, "afterNestedIf", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterNestedIf'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterOuterIf' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterOuterIf", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterOuterIf' with expr
            try {
                engine.setVariable(sid, "afterOuterIf", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterOuterIf'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterSingle' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterSingle", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterSingle' with expr
            try {
                engine.setVariable(sid, "afterSingle", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterSingle'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'afterTrans' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "afterTrans", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'afterTrans' with expr
            try {
                engine.setVariable(sid, "afterTrans", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='afterTrans'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'initRan' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "initRan", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'initRan' with expr
            try {
                engine.setVariable(sid, "initRan", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='initRan'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'pairs' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "pairs", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'pairs' with expr
            try {
                engine.setVariable(sid, "pairs", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='pairs'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'sum' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "sum", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'sum' with expr
            try {
                engine.setVariable(sid, "sum", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='sum'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'outer' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "outer", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'outer' with expr
            try {
                engine.setVariable(sid, "outer", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("{1, 2}", "[1, 2]")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='outer'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'inner' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "inner", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'inner' with expr
            try {
                engine.setVariable(sid, "inner", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("{10, 20}", "[10, 20]")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='inner'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'o' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "o", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'o' with expr
            try {
                engine.setVariable(sid, "o", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='o'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'i' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "i", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'i' with expr
            try {
                engine.setVariable(sid, "i", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='i'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'obj' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "obj", AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'obj' with expr
            try {
                engine.setVariable(sid, "obj", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("{}", "({})")))
            } catch (e: Exception) {
                raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='obj'> expr failed to evaluate")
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
            raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: AnErrorEndsTheBlockItWasRaisedInEvent) {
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
    override fun bindCurrentEvent(event: AnErrorEndsTheBlockItWasRaisedInEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: AnErrorEndsTheBlockItWasRaisedInState, event: AnErrorEndsTheBlockItWasRaisedInEvent?): EnabledTransition<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>? = when (state) {
        is AnErrorEndsTheBlockItWasRaisedInState.P -> firstEnabledTransitionOfP(state, event)
        else -> null
    }


    // p's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfP(state: AnErrorEndsTheBlockItWasRaisedInState, event: AnErrorEndsTheBlockItWasRaisedInEvent?): EnabledTransition<AnErrorEndsTheBlockItWasRaisedInState, HistoryId>? = when {
        event is AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution -> TransitionsPart0.transitionPAt0
        event is AnErrorEndsTheBlockItWasRaisedInEvent.T -> TransitionsPart0.transitionPAt1
        event is AnErrorEndsTheBlockItWasRaisedInEvent.Finish -> TransitionsPart0.transitionPAt2
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:42 :: _machine
    override fun onEntry(state: AnErrorEndsTheBlockItWasRaisedInState, isDefaultEntry: Boolean) {
        when (state) {
            is AnErrorEndsTheBlockItWasRaisedInState.Done -> onEntryOfDone()
            is AnErrorEndsTheBlockItWasRaisedInState.P -> onEntryOfP(isDefaultEntry)
            is AnErrorEndsTheBlockItWasRaisedInState.Q -> onEntryOfQ()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:156 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfP(isDefaultEntry: Boolean) {
                // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:74 :: p :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("obj.missing.deep", "obj.missing.deep"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterSingle", "afterSingle"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.3.2: the <initial> transition's content runs when,
                // and only when, this state's initial state is entered by
                // default — not when the state is entered only as the ancestor
                // of a deeper target.
                if (isDefaultEntry) {
                    // W3C SCXML 4.9: its own block, ended by `return@run`.
                    run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("initRan", "initRan"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                    }
                }
    }

    private fun onEntryOfQ() {
                // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:94 :: q :: _state_body
                // W3C SCXML 3.8: Onentry block 1/9
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("obj.missing.deep", "obj.missing.deep"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterAssign", "afterAssign"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 2/9
                run {


            // W3C SCXML 4.9: a script that fails has raised error.execution, and
            // the error ends the block.
            if (!executeScriptBlock(com.sce.runtime.ScriptSource.lua("obj.missing.deep = 1", "obj.missing.deep = 1;"))) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterScript", "afterScript"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 3/9
                run {

            // W3C SCXML 4.7: Log expression evaluation. An expression that fails
            // raises error.execution (W3C SCXML 5.9), and the error ends the
            // block (W3C SCXML 4.9).
            if (run log@{
                try {
                    println("unreadable: " + (scriptEngine?.evaluateExpr(scriptSessionId ?: "", com.sce.runtime.ScriptSource.lua("obj.missing.deep", "obj.missing.deep"))?.toString() ?: ""))
                    false
                } catch (_: Exception) {
                    raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<log> expr failed to evaluate")
                    true
                }
            }) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterLog", "afterLog"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 4/9
                run {


            // W3C SCXML 6.3: Dynamic sendid evaluation (test210). A sendidexpr
            // that fails raises error.execution (W3C SCXML 5.9), and the error
            // ends the block (W3C SCXML 4.9).
            if (run cancel@{
                assertScriptSession()
                val engineCancel = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                val sidCancel = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                try {
                    val v = engineCancel.evaluateExpr(sidCancel, com.sce.runtime.ScriptSource.lua("obj.missing.deep", "obj.missing.deep"))
                    val sendidToCancel = v?.toString() ?: ""
                    if (sendidToCancel.isNotEmpty()) cancelSend(sendidToCancel)
                    false
                } catch (_: Exception) {
                    raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<cancel> sendidexpr failed to evaluate")
                    true
                }
            }) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterCancel", "afterCancel"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 5/9
                run {


            var ifCondFailed1 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("true", "true")) { ifCondFailed1 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("obj.missing.deep", "obj.missing.deep"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterIfInner", "afterIfInner"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
            }
            if (ifCondFailed1) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterIf", "afterIf"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 6/9
                run {


            var ifCondFailed2 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("_scxml_truthy(obj.missing.deep)", "obj.missing.deep")) { ifCondFailed2 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("ifThen", "ifThen"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
            } else {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("ifElse", "ifElse"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
            }
            if (ifCondFailed2) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterIfCond", "afterIfCond"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 7/9
                run {


            var ifCondFailed3 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("false", "false")) { ifCondFailed3 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("elseifThen", "elseifThen"), com.sce.runtime.ScriptSource.lua("2", "2"))) {
                return@run
            }
            } else if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("_scxml_truthy(obj.missing.deep)", "obj.missing.deep")) { ifCondFailed3 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("elseifThen", "elseifThen"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
            } else {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("elseifElse", "elseifElse"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
            }
            if (ifCondFailed3) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterElseifCond", "afterElseifCond"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 8/9
                run {


            var ifCondFailed4 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("true", "true")) { ifCondFailed4 = true }) {


            var ifCondFailed5 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("_scxml_truthy(obj.missing.deep)", "obj.missing.deep")) { ifCondFailed5 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("ifThen", "ifThen"), com.sce.runtime.ScriptSource.lua("2", "2"))) {
                return@run
            }
            }
            if (ifCondFailed5) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterNestedIf", "afterNestedIf"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
            }
            if (ifCondFailed4) {
                return@run
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterOuterIf", "afterOuterIf"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 9/9
                run {


            if (run foreach@{
                assertScriptSession()
                val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                try {
                    engine.executeForeach(sid, com.sce.runtime.ScriptSource.lua("outer", "outer"), "o", "") {


            if (run foreach@{
                assertScriptSession()
                val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                try {
                    engine.executeForeach(sid, com.sce.runtime.ScriptSource.lua("inner", "inner"), "i", "") {


            engine.assign(sid, com.sce.runtime.ScriptSource.lua("pairs", "pairs"), com.sce.runtime.ScriptSource.lua("_scxml_add(pairs, 1)", "pairs + 1"))


            engine.assign(sid, com.sce.runtime.ScriptSource.lua("sum", "sum"), com.sce.runtime.ScriptSource.lua("_scxml_add(sum, (o * i))", "sum + o * i"))
                    }
                    false
                } catch (e: com.sce.runtime.ActionBlockAbort) {
                    // W3C SCXML 4.9: a body element raised its error and ended the
                    // block; nothing more is raised here.
                    true
                } catch (e: Exception) {
                    raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.FOREACH_INVALID, "<foreach array='inner'> failed to iterate")
                    true
                }
            }) {
                // W3C SCXML 4.6 + 4.9: the block that contains the <foreach> ends.
                throw com.sce.runtime.ActionBlockAbort()
            } // end of run foreach@
                    }
                    false
                } catch (e: com.sce.runtime.ActionBlockAbort) {
                    // W3C SCXML 4.9: a body element raised its error and ended the
                    // block; nothing more is raised here.
                    true
                } catch (e: Exception) {
                    raisePlatformError(AnErrorEndsTheBlockItWasRaisedInEvent.Error.Execution, ErrorReason.FOREACH_INVALID, "<foreach array='outer'> failed to iterate")
                    true
                }
            }) {
                // W3C SCXML 4.6 + 4.9: the block that contains the <foreach> ends.
                return@run
            } // end of run foreach@
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:42 :: _machine
    override fun onExit(state: AnErrorEndsTheBlockItWasRaisedInState) {
        when (state) {
            is AnErrorEndsTheBlockItWasRaisedInState.Done -> onExitOfDone()
            is AnErrorEndsTheBlockItWasRaisedInState.P -> onExitOfP()
            is AnErrorEndsTheBlockItWasRaisedInState.Q -> onExitOfQ()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:156 :: done :: _state_body
    }

    private fun onExitOfP() {
                // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:74 :: p :: _state_body
    }

    private fun onExitOfQ() {
                // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:94 :: q :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:42 :: _machine
    override fun executeTransitionContent(source: AnErrorEndsTheBlockItWasRaisedInState, transitionIndex: Int) {
        when (source) {
            is AnErrorEndsTheBlockItWasRaisedInState.P -> transitionContentOfP(transitionIndex)
            else -> {}
        }
    }


    // The content of `p`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfP(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfPAt0()
            1 -> transitionContentOfPAt1()
            else -> {}
        }
    }


    private fun transitionContentOfPAt0() {
                // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:85 :: p :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("errors", "errors"), com.sce.runtime.ScriptSource.lua("_scxml_add(errors, 1)", "errors + 1"))) {
                return
            }
    }

    private fun transitionContentOfPAt1() {
                // SCE-MAP: an_error_ends_the_block_it_was_raised_in.scxml:88 :: p :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("obj.missing.deep", "obj.missing.deep"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("afterTrans", "afterTrans"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
    }
}
