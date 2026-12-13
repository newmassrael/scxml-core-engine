// SCE-GENERATED — DO NOT EDIT
// source-hash: 387554cf9d8d5415c8347a9554c4bb2db1133a43787a7fb935ba3f3f9103b433
// source: invoke_param_error_starts_the_child.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/invoke_param_error_starts_the_child/invoke_param_error_starts_the_child.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: invoke_param_error_starts_the_child.scxml:52 :: _machine

package com.sce.integration.invoke_param_error_starts_the_child

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface InvokeParamErrorStartsTheChildState : State {
    data object FailBrokenParamSeeded : InvokeParamErrorStartsTheChildState
    data object FailGoodParamLost : InvokeParamErrorStartsTheChildState
    data object FailInvokeNotStarted : InvokeParamErrorStartsTheChildState
    data object FailNoParamError : InvokeParamErrorStartsTheChildState
    data object ParamPhase : InvokeParamErrorStartsTheChildState
    data object Pass : InvokeParamErrorStartsTheChildState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface InvokeParamErrorStartsTheChildEvent : Event {
    data object ChildUp : InvokeParamErrorStartsTheChildEvent
    sealed interface Done : InvokeParamErrorStartsTheChildEvent {
        data object Invoke : Done
    }
    sealed interface Error : InvokeParamErrorStartsTheChildEvent {
        data object Execution : Error
    }
    data object Timeout : InvokeParamErrorStartsTheChildEvent
}
// --- State Machine (W3C SCXML) ---

class InvokeParamErrorStartsTheChildStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<InvokeParamErrorStartsTheChildState, InvokeParamErrorStartsTheChildEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `sawParamError` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `sawParamError` was assigned a value of another type, or the engine refused.
     */
    fun sawParamError(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "sawParamError")

    override val initialState: InvokeParamErrorStartsTheChildState = InvokeParamErrorStartsTheChildState.ParamPhase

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
    override fun isFinalState(state: InvokeParamErrorStartsTheChildState): Boolean = when (state) {
        is InvokeParamErrorStartsTheChildState.FailBrokenParamSeeded -> true
        is InvokeParamErrorStartsTheChildState.FailGoodParamLost -> true
        is InvokeParamErrorStartsTheChildState.FailInvokeNotStarted -> true
        is InvokeParamErrorStartsTheChildState.FailNoParamError -> true
        is InvokeParamErrorStartsTheChildState.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<InvokeParamErrorStartsTheChildState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<InvokeParamErrorStartsTheChildState, HistoryId>> =
            listOf(StateTarget(InvokeParamErrorStartsTheChildState.ParamPhase))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: paramPhase's transition 0, as the microstep reads it.
        val transitionParamPhaseAt0 = EnabledTransition<InvokeParamErrorStartsTheChildState, HistoryId>(
            InvokeParamErrorStartsTheChildState.ParamPhase,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: paramPhase's transition 1, as the microstep reads it.
        val transitionParamPhaseAt1 = EnabledTransition<InvokeParamErrorStartsTheChildState, HistoryId>(
            InvokeParamErrorStartsTheChildState.ParamPhase,
            listOf(StateTarget(InvokeParamErrorStartsTheChildState.FailNoParamError)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: paramPhase's transition 2, as the microstep reads it.
        val transitionParamPhaseAt2 = EnabledTransition<InvokeParamErrorStartsTheChildState, HistoryId>(
            InvokeParamErrorStartsTheChildState.ParamPhase,
            listOf(StateTarget(InvokeParamErrorStartsTheChildState.FailGoodParamLost)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: paramPhase's transition 3, as the microstep reads it.
        val transitionParamPhaseAt3 = EnabledTransition<InvokeParamErrorStartsTheChildState, HistoryId>(
            InvokeParamErrorStartsTheChildState.ParamPhase,
            listOf(StateTarget(InvokeParamErrorStartsTheChildState.FailBrokenParamSeeded)),
            3,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: paramPhase's transition 4, as the microstep reads it.
        val transitionParamPhaseAt4 = EnabledTransition<InvokeParamErrorStartsTheChildState, HistoryId>(
            InvokeParamErrorStartsTheChildState.ParamPhase,
            listOf(StateTarget(InvokeParamErrorStartsTheChildState.Pass)),
            4,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: paramPhase's transition 5, as the microstep reads it.
        val transitionParamPhaseAt5 = EnabledTransition<InvokeParamErrorStartsTheChildState, HistoryId>(
            InvokeParamErrorStartsTheChildState.ParamPhase,
            listOf(StateTarget(InvokeParamErrorStartsTheChildState.FailInvokeNotStarted)),
            5,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): InvokeParamErrorStartsTheChildState? = when (stateId) {
        "failBrokenParamSeeded" -> InvokeParamErrorStartsTheChildState.FailBrokenParamSeeded
        "failGoodParamLost" -> InvokeParamErrorStartsTheChildState.FailGoodParamLost
        "failInvokeNotStarted" -> InvokeParamErrorStartsTheChildState.FailInvokeNotStarted
        "failNoParamError" -> InvokeParamErrorStartsTheChildState.FailNoParamError
        "paramPhase" -> InvokeParamErrorStartsTheChildState.ParamPhase
        "pass" -> InvokeParamErrorStartsTheChildState.Pass
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: InvokeParamErrorStartsTheChildState): String = when (state) {
        is InvokeParamErrorStartsTheChildState.FailBrokenParamSeeded -> "failBrokenParamSeeded"
        is InvokeParamErrorStartsTheChildState.FailGoodParamLost -> "failGoodParamLost"
        is InvokeParamErrorStartsTheChildState.FailInvokeNotStarted -> "failInvokeNotStarted"
        is InvokeParamErrorStartsTheChildState.FailNoParamError -> "failNoParamError"
        is InvokeParamErrorStartsTheChildState.ParamPhase -> "paramPhase"
        is InvokeParamErrorStartsTheChildState.Pass -> "pass"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: InvokeParamErrorStartsTheChildState): Int = when (state) {
        is InvokeParamErrorStartsTheChildState.FailBrokenParamSeeded -> 5
        is InvokeParamErrorStartsTheChildState.FailGoodParamLost -> 4
        is InvokeParamErrorStartsTheChildState.FailInvokeNotStarted -> 3
        is InvokeParamErrorStartsTheChildState.FailNoParamError -> 2
        is InvokeParamErrorStartsTheChildState.ParamPhase -> 0
        is InvokeParamErrorStartsTheChildState.Pass -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): InvokeParamErrorStartsTheChildEvent? = when (name) {
        "childUp" -> InvokeParamErrorStartsTheChildEvent.ChildUp
        "done.invoke" -> InvokeParamErrorStartsTheChildEvent.Done.Invoke
        "error.execution" -> InvokeParamErrorStartsTheChildEvent.Error.Execution
        "timeout" -> InvokeParamErrorStartsTheChildEvent.Timeout
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: InvokeParamErrorStartsTheChildEvent): String? = when (event) {
        is InvokeParamErrorStartsTheChildEvent.ChildUp -> "childUp"
        is InvokeParamErrorStartsTheChildEvent.Done.Invoke -> "done.invoke"
        is InvokeParamErrorStartsTheChildEvent.Error.Execution -> "error.execution"
        is InvokeParamErrorStartsTheChildEvent.Timeout -> "timeout"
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
            "invoke_param_error_starts_the_child",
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
        // §scxml-6.4: 'nothing' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "nothing", InvokeParamErrorStartsTheChildEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'nothing' with expr
            try {
                engine.setVariable(sid, "nothing", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("nil", "null")))
            } catch (e: Exception) {
                raisePlatformError(InvokeParamErrorStartsTheChildEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='nothing'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'sawParamError' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "sawParamError", InvokeParamErrorStartsTheChildEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'sawParamError' with expr
            try {
                engine.setVariable(sid, "sawParamError", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(InvokeParamErrorStartsTheChildEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='sawParamError'> expr failed to evaluate")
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
            raisePlatformError(InvokeParamErrorStartsTheChildEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(InvokeParamErrorStartsTheChildEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(InvokeParamErrorStartsTheChildEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(InvokeParamErrorStartsTheChildEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: InvokeParamErrorStartsTheChildEvent) {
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
    override fun bindCurrentEvent(event: InvokeParamErrorStartsTheChildEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: InvokeParamErrorStartsTheChildState, event: InvokeParamErrorStartsTheChildEvent?): EnabledTransition<InvokeParamErrorStartsTheChildState, HistoryId>? = when (state) {
        is InvokeParamErrorStartsTheChildState.ParamPhase -> firstEnabledTransitionOfParamPhase(state, event)
        else -> null
    }


    // paramPhase's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfParamPhase(state: InvokeParamErrorStartsTheChildState, event: InvokeParamErrorStartsTheChildEvent?): EnabledTransition<InvokeParamErrorStartsTheChildState, HistoryId>? = when {
        event is InvokeParamErrorStartsTheChildEvent.Error.Execution -> TransitionsPart0.transitionParamPhaseAt0
        event is InvokeParamErrorStartsTheChildEvent.ChildUp && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(sawParamError ~= 1)", "sawParamError !== 1")) -> TransitionsPart0.transitionParamPhaseAt1
        event is InvokeParamErrorStartsTheChildEvent.ChildUp && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.data.kept ~= \"here\")", "_event.data.kept !== 'here'")) -> TransitionsPart0.transitionParamPhaseAt2
        event is InvokeParamErrorStartsTheChildEvent.ChildUp && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.data.brokenPlaceholder == true)", "_event.data.brokenPlaceholder === true")) -> TransitionsPart0.transitionParamPhaseAt3
        event is InvokeParamErrorStartsTheChildEvent.ChildUp -> TransitionsPart0.transitionParamPhaseAt4
        event is InvokeParamErrorStartsTheChildEvent.Timeout -> TransitionsPart0.transitionParamPhaseAt5
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: invoke_param_error_starts_the_child.scxml:52 :: _machine
    override fun onEntry(state: InvokeParamErrorStartsTheChildState, isDefaultEntry: Boolean) {
        when (state) {
            is InvokeParamErrorStartsTheChildState.FailBrokenParamSeeded -> onEntryOfFailBrokenParamSeeded()
            is InvokeParamErrorStartsTheChildState.FailGoodParamLost -> onEntryOfFailGoodParamLost()
            is InvokeParamErrorStartsTheChildState.FailInvokeNotStarted -> onEntryOfFailInvokeNotStarted()
            is InvokeParamErrorStartsTheChildState.FailNoParamError -> onEntryOfFailNoParamError()
            is InvokeParamErrorStartsTheChildState.ParamPhase -> onEntryOfParamPhase()
            is InvokeParamErrorStartsTheChildState.Pass -> onEntryOfPass()
        }
    }


    private fun onEntryOfFailBrokenParamSeeded() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:132 :: failBrokenParamSeeded :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailGoodParamLost() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:131 :: failGoodParamLost :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailInvokeNotStarted() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:130 :: failInvokeNotStarted :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailNoParamError() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:129 :: failNoParamError :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfParamPhase() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:70 :: paramPhase :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", 3000000L, InvokeParamErrorStartsTheChildEvent.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv_probe", InvokeParamErrorStartsTheChildState.ParamPhase)
    }

    private fun onEntryOfPass() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:128 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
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
    private fun deferStaticInvoke(invokeId: String, state: InvokeParamErrorStartsTheChildState) {
        when (invokeId) {
            "inv_probe" -> startInvokeOfParamPhaseAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfParamPhaseAt0(state: InvokeParamErrorStartsTheChildState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "paramPhase.${nextInvokeStart("inv_probe")}.inv_probe"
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
                            invokeParams["kept"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("\"here\"", "'here'"))
                        } catch (_: Exception) {
                            raisePlatformError(InvokeParamErrorStartsTheChildEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='kept'> could not be read")
                        }
                        // §scxml-5.7.1: a `<param>` that will not evaluate costs
                        // `error.execution` AND the name and value — nothing else: the
                        // child still starts. The map insert is inside the `try`, so a
                        // failure leaves the name absent.
                        try {
                            invokeParams["broken"] = engineInv.evaluateExpr(sidInv, com.sce.runtime.ScriptSource.lua("nothing.deep", "nothing.deep"))
                        } catch (_: Exception) {
                            raisePlatformError(InvokeParamErrorStartsTheChildEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> <param name='broken'> could not be read")
                        }

                    val childSM = adoptChild(InvokeParamErrorStartsTheChildSceSynthInvokeInvProbeStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    setInvokeParams(childSM, invokeParams)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv_probe", childSM, false, InvokeParamErrorStartsTheChildEvent.Done.Invoke, "", generatedInvokeId, "", "invoke_param_error_starts_the_child__sce_synth_invoke__inv_probe", "inv_probe")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: invoke_param_error_starts_the_child.scxml:52 :: _machine
    override fun onExit(state: InvokeParamErrorStartsTheChildState) {
        when (state) {
            is InvokeParamErrorStartsTheChildState.FailBrokenParamSeeded -> onExitOfFailBrokenParamSeeded()
            is InvokeParamErrorStartsTheChildState.FailGoodParamLost -> onExitOfFailGoodParamLost()
            is InvokeParamErrorStartsTheChildState.FailInvokeNotStarted -> onExitOfFailInvokeNotStarted()
            is InvokeParamErrorStartsTheChildState.FailNoParamError -> onExitOfFailNoParamError()
            is InvokeParamErrorStartsTheChildState.ParamPhase -> onExitOfParamPhase()
            is InvokeParamErrorStartsTheChildState.Pass -> onExitOfPass()
        }
    }


    private fun onExitOfFailBrokenParamSeeded() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:132 :: failBrokenParamSeeded :: _state_body
    }

    private fun onExitOfFailGoodParamLost() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:131 :: failGoodParamLost :: _state_body
    }

    private fun onExitOfFailInvokeNotStarted() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:130 :: failInvokeNotStarted :: _state_body
    }

    private fun onExitOfFailNoParamError() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:129 :: failNoParamError :: _state_body
    }

    private fun onExitOfParamPhase() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:70 :: paramPhase :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(InvokeParamErrorStartsTheChildState.ParamPhase)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv_probe")
    }

    private fun onExitOfPass() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:128 :: pass :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: invoke_param_error_starts_the_child.scxml:52 :: _machine
    override fun executeTransitionContent(source: InvokeParamErrorStartsTheChildState, transitionIndex: Int) {
        when (source) {
            is InvokeParamErrorStartsTheChildState.ParamPhase -> transitionContentOfParamPhase(transitionIndex)
            else -> {}
        }
    }


    // The content of `paramPhase`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfParamPhase(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfParamPhaseAt0()
            else -> {}
        }
    }


    private fun transitionContentOfParamPhaseAt0() {
                // SCE-MAP: invoke_param_error_starts_the_child.scxml:117 :: paramPhase :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("sawParamError", "sawParamError"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
    }
}
