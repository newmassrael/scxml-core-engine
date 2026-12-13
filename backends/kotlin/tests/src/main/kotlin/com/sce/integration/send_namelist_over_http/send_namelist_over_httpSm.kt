// SCE-GENERATED — DO NOT EDIT
// source-hash: 4ee53cfb47d1fc9305452f53c97089f2edfbc8978dab68d1b49e898f5eb29582
// source: send_namelist_over_http.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/send_namelist_over_http/send_namelist_over_http.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: send_namelist_over_http.scxml:51 :: _machine

package com.sce.integration.send_namelist_over_http

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface SendNamelistOverHttpState : State {
    data object DiscardPhase : SendNamelistOverHttpState
    data object FailMessageNotDiscarded : SendNamelistOverHttpState
    data object FailNamelistNeverArrived : SendNamelistOverHttpState
    data object FailNamelistNotPosted : SendNamelistOverHttpState
    data object FailNoNamelistError : SendNamelistOverHttpState
    data object MapPhase : SendNamelistOverHttpState
    data object MapVerdict : SendNamelistOverHttpState
    data object Pass : SendNamelistOverHttpState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface SendNamelistOverHttpEvent : Event {
    sealed interface Error : SendNamelistOverHttpEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Mapped : SendNamelistOverHttpEvent
    data object ShouldNotArrive : SendNamelistOverHttpEvent
    data object TimeoutDiscard : SendNamelistOverHttpEvent
    data object TimeoutMap : SendNamelistOverHttpEvent
}
// --- State Machine (W3C SCXML) ---

class SendNamelistOverHttpStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<SendNamelistOverHttpState, SendNamelistOverHttpEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `Var1` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `Var1` was assigned a value of another type, or the engine refused.
     */
    fun Var1(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "Var1")

    /**
     * §scxml-5.3: what the `echoed` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `echoed` was assigned a value of another type, or the engine refused.
     */
    fun echoed(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "echoed")

    /**
     * §scxml-5.3: what the `sawNamelistError` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `sawNamelistError` was assigned a value of another type, or the engine refused.
     */
    fun sawNamelistError(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "sawNamelistError")

    override val initialState: SendNamelistOverHttpState = SendNamelistOverHttpState.MapPhase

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
    override fun isFinalState(state: SendNamelistOverHttpState): Boolean = when (state) {
        is SendNamelistOverHttpState.FailMessageNotDiscarded -> true
        is SendNamelistOverHttpState.FailNamelistNeverArrived -> true
        is SendNamelistOverHttpState.FailNamelistNotPosted -> true
        is SendNamelistOverHttpState.FailNoNamelistError -> true
        is SendNamelistOverHttpState.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<SendNamelistOverHttpState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<SendNamelistOverHttpState, HistoryId>> =
            listOf(StateTarget(SendNamelistOverHttpState.MapPhase))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: discardPhase's transition 0, as the microstep reads it.
        val transitionDiscardPhaseAt0 = EnabledTransition<SendNamelistOverHttpState, HistoryId>(
            SendNamelistOverHttpState.DiscardPhase,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: discardPhase's transition 1, as the microstep reads it.
        val transitionDiscardPhaseAt1 = EnabledTransition<SendNamelistOverHttpState, HistoryId>(
            SendNamelistOverHttpState.DiscardPhase,
            listOf(StateTarget(SendNamelistOverHttpState.FailMessageNotDiscarded)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: discardPhase's transition 2, as the microstep reads it.
        val transitionDiscardPhaseAt2 = EnabledTransition<SendNamelistOverHttpState, HistoryId>(
            SendNamelistOverHttpState.DiscardPhase,
            listOf(StateTarget(SendNamelistOverHttpState.FailNoNamelistError)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: discardPhase's transition 3, as the microstep reads it.
        val transitionDiscardPhaseAt3 = EnabledTransition<SendNamelistOverHttpState, HistoryId>(
            SendNamelistOverHttpState.DiscardPhase,
            listOf(StateTarget(SendNamelistOverHttpState.Pass)),
            3,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: mapPhase's transition 0, as the microstep reads it.
        val transitionMapPhaseAt0 = EnabledTransition<SendNamelistOverHttpState, HistoryId>(
            SendNamelistOverHttpState.MapPhase,
            listOf(StateTarget(SendNamelistOverHttpState.MapVerdict)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: mapPhase's transition 1, as the microstep reads it.
        val transitionMapPhaseAt1 = EnabledTransition<SendNamelistOverHttpState, HistoryId>(
            SendNamelistOverHttpState.MapPhase,
            listOf(StateTarget(SendNamelistOverHttpState.FailNamelistNeverArrived)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: mapVerdict's transition 0, as the microstep reads it.
        val transitionMapVerdictAt0 = EnabledTransition<SendNamelistOverHttpState, HistoryId>(
            SendNamelistOverHttpState.MapVerdict,
            listOf(StateTarget(SendNamelistOverHttpState.DiscardPhase)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: mapVerdict's transition 1, as the microstep reads it.
        val transitionMapVerdictAt1 = EnabledTransition<SendNamelistOverHttpState, HistoryId>(
            SendNamelistOverHttpState.MapVerdict,
            listOf(StateTarget(SendNamelistOverHttpState.FailNamelistNotPosted)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): SendNamelistOverHttpState? = when (stateId) {
        "discardPhase" -> SendNamelistOverHttpState.DiscardPhase
        "failMessageNotDiscarded" -> SendNamelistOverHttpState.FailMessageNotDiscarded
        "failNamelistNeverArrived" -> SendNamelistOverHttpState.FailNamelistNeverArrived
        "failNamelistNotPosted" -> SendNamelistOverHttpState.FailNamelistNotPosted
        "failNoNamelistError" -> SendNamelistOverHttpState.FailNoNamelistError
        "mapPhase" -> SendNamelistOverHttpState.MapPhase
        "mapVerdict" -> SendNamelistOverHttpState.MapVerdict
        "pass" -> SendNamelistOverHttpState.Pass
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: SendNamelistOverHttpState): String = when (state) {
        is SendNamelistOverHttpState.DiscardPhase -> "discardPhase"
        is SendNamelistOverHttpState.FailMessageNotDiscarded -> "failMessageNotDiscarded"
        is SendNamelistOverHttpState.FailNamelistNeverArrived -> "failNamelistNeverArrived"
        is SendNamelistOverHttpState.FailNamelistNotPosted -> "failNamelistNotPosted"
        is SendNamelistOverHttpState.FailNoNamelistError -> "failNoNamelistError"
        is SendNamelistOverHttpState.MapPhase -> "mapPhase"
        is SendNamelistOverHttpState.MapVerdict -> "mapVerdict"
        is SendNamelistOverHttpState.Pass -> "pass"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: SendNamelistOverHttpState): Int = when (state) {
        is SendNamelistOverHttpState.DiscardPhase -> 2
        is SendNamelistOverHttpState.FailMessageNotDiscarded -> 6
        is SendNamelistOverHttpState.FailNamelistNeverArrived -> 4
        is SendNamelistOverHttpState.FailNamelistNotPosted -> 5
        is SendNamelistOverHttpState.FailNoNamelistError -> 7
        is SendNamelistOverHttpState.MapPhase -> 0
        is SendNamelistOverHttpState.MapVerdict -> 1
        is SendNamelistOverHttpState.Pass -> 3
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): SendNamelistOverHttpEvent? = when (name) {
        "error.communication" -> SendNamelistOverHttpEvent.Error.Communication
        "error.execution" -> SendNamelistOverHttpEvent.Error.Execution
        "mapped" -> SendNamelistOverHttpEvent.Mapped
        "shouldNotArrive" -> SendNamelistOverHttpEvent.ShouldNotArrive
        "timeoutDiscard" -> SendNamelistOverHttpEvent.TimeoutDiscard
        "timeoutMap" -> SendNamelistOverHttpEvent.TimeoutMap
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: SendNamelistOverHttpEvent): String? = when (event) {
        is SendNamelistOverHttpEvent.Error.Communication -> "error.communication"
        is SendNamelistOverHttpEvent.Error.Execution -> "error.execution"
        is SendNamelistOverHttpEvent.Mapped -> "mapped"
        is SendNamelistOverHttpEvent.ShouldNotArrive -> "shouldNotArrive"
        is SendNamelistOverHttpEvent.TimeoutDiscard -> "timeoutDiscard"
        is SendNamelistOverHttpEvent.TimeoutMap -> "timeoutMap"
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
            "send_namelist_over_http",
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
        // §scxml-6.4: 'Var1' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "Var1", SendNamelistOverHttpEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'Var1' with expr
            try {
                engine.setVariable(sid, "Var1", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("2", "2")))
            } catch (e: Exception) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='Var1'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'echoed' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "echoed", SendNamelistOverHttpEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'echoed' with expr
            try {
                engine.setVariable(sid, "echoed", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='echoed'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'sawNamelistError' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "sawNamelistError", SendNamelistOverHttpEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'sawNamelistError' with expr
            try {
                engine.setVariable(sid, "sawNamelistError", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='sawNamelistError'> expr failed to evaluate")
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
            raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: SendNamelistOverHttpEvent) {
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
    override fun bindCurrentEvent(event: SendNamelistOverHttpEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: SendNamelistOverHttpState, event: SendNamelistOverHttpEvent?): EnabledTransition<SendNamelistOverHttpState, HistoryId>? = when (state) {
        is SendNamelistOverHttpState.DiscardPhase -> firstEnabledTransitionOfDiscardPhase(state, event)
        is SendNamelistOverHttpState.MapPhase -> firstEnabledTransitionOfMapPhase(state, event)
        is SendNamelistOverHttpState.MapVerdict -> firstEnabledTransitionOfMapVerdict(state, event)
        else -> null
    }


    // discardPhase's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfDiscardPhase(state: SendNamelistOverHttpState, event: SendNamelistOverHttpEvent?): EnabledTransition<SendNamelistOverHttpState, HistoryId>? = when {
        event is SendNamelistOverHttpEvent.Error.Execution -> TransitionsPart0.transitionDiscardPhaseAt0
        event is SendNamelistOverHttpEvent.ShouldNotArrive -> TransitionsPart0.transitionDiscardPhaseAt1
        event is SendNamelistOverHttpEvent.TimeoutDiscard && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(sawNamelistError ~= 1)", "sawNamelistError !== 1")) -> TransitionsPart0.transitionDiscardPhaseAt2
        event is SendNamelistOverHttpEvent.TimeoutDiscard -> TransitionsPart0.transitionDiscardPhaseAt3
        else -> null
    }


    // mapPhase's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfMapPhase(state: SendNamelistOverHttpState, event: SendNamelistOverHttpEvent?): EnabledTransition<SendNamelistOverHttpState, HistoryId>? = when {
        event is SendNamelistOverHttpEvent.Mapped -> TransitionsPart0.transitionMapPhaseAt0
        event is SendNamelistOverHttpEvent.TimeoutMap -> TransitionsPart0.transitionMapPhaseAt1
        else -> null
    }


    // mapVerdict's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfMapVerdict(state: SendNamelistOverHttpState, event: SendNamelistOverHttpEvent?): EnabledTransition<SendNamelistOverHttpState, HistoryId>? = when {
        event == null && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("_scxml_eq(echoed, 2)", "echoed == 2")) -> TransitionsPart0.transitionMapVerdictAt0
        event == null -> TransitionsPart0.transitionMapVerdictAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: send_namelist_over_http.scxml:51 :: _machine
    override fun onEntry(state: SendNamelistOverHttpState, isDefaultEntry: Boolean) {
        when (state) {
            is SendNamelistOverHttpState.DiscardPhase -> onEntryOfDiscardPhase()
            is SendNamelistOverHttpState.FailMessageNotDiscarded -> onEntryOfFailMessageNotDiscarded()
            is SendNamelistOverHttpState.FailNamelistNeverArrived -> onEntryOfFailNamelistNeverArrived()
            is SendNamelistOverHttpState.FailNamelistNotPosted -> onEntryOfFailNamelistNotPosted()
            is SendNamelistOverHttpState.FailNoNamelistError -> onEntryOfFailNoNamelistError()
            is SendNamelistOverHttpState.MapPhase -> onEntryOfMapPhase()
            is SendNamelistOverHttpState.MapVerdict -> onEntryOfMapVerdict()
            is SendNamelistOverHttpState.Pass -> onEntryOfPass()
        }
    }


    private fun onEntryOfDiscardPhase() {
                // SCE-MAP: send_namelist_over_http.scxml:95 :: discardPhase :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_2", 2000000L, SendNamelistOverHttpEvent.TimeoutDiscard, EventMetadata.sentBy(sessionId, sendId = "__send_2", data = sendData))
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
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("_ioprocessors.basichttp.location", "_ioprocessors['basichttp'].location")))
            } catch (_: Exception) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_3")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_3")
                return@send true
            }
            // W3C SCXML 6.2 + B.2 (test553): a namelist names locations, and one
            // that is not declared is an argument that cannot be evaluated —
            // one error however many of its names are bad.
            val sendNamelist = mutableListOf<Pair<String, Any?>>()
            if (!argEngine.hasVariable(argSid, "__sce_not_declared__")) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<send> namelist names '__sce_not_declared__', which is not declared", "__send_3")
                return@send true
            }
            try {
                sendNamelist.add("__sce_not_declared__" to argEngine.getVariable(argSid, "__sce_not_declared__"))
            } catch (_: Exception) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<send> namelist entry '__sce_not_declared__' could not be read", "__send_3")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(SendNamelistOverHttpEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_3")
                return@send true
            }
            val sendPayload = mutableMapOf<String, Any?>()
            // W3C SCXML C.1: namelist variables become top-level keys in the
            // data table — the values the prologue read, after the params.
            for ((name, value) in sendNamelist) sendPayload[name] = value
            val sendData = buildJsonFromParams(sendPayload)
            // The same pairs as the text a form carries (W3C SCXML C.2), so no
            // `<param>` is evaluated twice.
            val sendWireParams = sendPayload.mapValues { (_, v) ->
                if (v is RepeatedParam) v.values.map { valueToWireString(it) } else listOf(valueToWireString(v))
            }
            // W3C SCXML C.2: BasicHTTP send — one arm for a static and a dynamic target
            if (!_rt.startsWith("http://") && !_rt.startsWith("https://")) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Communication, ErrorReason.HTTP_TARGET_INVALID, "<send> over BasicHTTPEventProcessor resolved a target that is not an http(s) URL", "__send_3")
                return@send true
            }
            val httpContent = ""
            performHttpSend(_rt, "shouldNotArrive", httpContent, sendWireParams, "__send_3")
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfFailMessageNotDiscarded() {
                // SCE-MAP: send_namelist_over_http.scxml:118 :: failMessageNotDiscarded :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailNamelistNeverArrived() {
                // SCE-MAP: send_namelist_over_http.scxml:116 :: failNamelistNeverArrived :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailNamelistNotPosted() {
                // SCE-MAP: send_namelist_over_http.scxml:117 :: failNamelistNotPosted :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailNoNamelistError() {
                // SCE-MAP: send_namelist_over_http.scxml:119 :: failNoNamelistError :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfMapPhase() {
                // SCE-MAP: send_namelist_over_http.scxml:71 :: mapPhase :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", 3000000L, SendNamelistOverHttpEvent.TimeoutMap, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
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
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("_ioprocessors.basichttp.location", "_ioprocessors['basichttp'].location")))
            } catch (_: Exception) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_1")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_1")
                return@send true
            }
            // W3C SCXML 6.2 + B.2 (test553): a namelist names locations, and one
            // that is not declared is an argument that cannot be evaluated —
            // one error however many of its names are bad.
            val sendNamelist = mutableListOf<Pair<String, Any?>>()
            if (!argEngine.hasVariable(argSid, "Var1")) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<send> namelist names 'Var1', which is not declared", "__send_1")
                return@send true
            }
            try {
                sendNamelist.add("Var1" to argEngine.getVariable(argSid, "Var1"))
            } catch (_: Exception) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<send> namelist entry 'Var1' could not be read", "__send_1")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(SendNamelistOverHttpEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_1")
                return@send true
            }
            val sendPayload = mutableMapOf<String, Any?>()
            // W3C SCXML C.1: namelist variables become top-level keys in the
            // data table — the values the prologue read, after the params.
            for ((name, value) in sendNamelist) sendPayload[name] = value
            val sendData = buildJsonFromParams(sendPayload)
            // The same pairs as the text a form carries (W3C SCXML C.2), so no
            // `<param>` is evaluated twice.
            val sendWireParams = sendPayload.mapValues { (_, v) ->
                if (v is RepeatedParam) v.values.map { valueToWireString(it) } else listOf(valueToWireString(v))
            }
            // W3C SCXML C.2: BasicHTTP send — one arm for a static and a dynamic target
            if (!_rt.startsWith("http://") && !_rt.startsWith("https://")) {
                raisePlatformError(SendNamelistOverHttpEvent.Error.Communication, ErrorReason.HTTP_TARGET_INVALID, "<send> over BasicHTTPEventProcessor resolved a target that is not an http(s) URL", "__send_1")
                return@send true
            }
            val httpContent = ""
            performHttpSend(_rt, "mapped", httpContent, sendWireParams, "__send_1")
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfMapVerdict() {
                // SCE-MAP: send_namelist_over_http.scxml:88 :: mapVerdict :: _state_body
    }

    private fun onEntryOfPass() {
                // SCE-MAP: send_namelist_over_http.scxml:115 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: send_namelist_over_http.scxml:51 :: _machine
    override fun onExit(state: SendNamelistOverHttpState) {
        when (state) {
            is SendNamelistOverHttpState.DiscardPhase -> onExitOfDiscardPhase()
            is SendNamelistOverHttpState.FailMessageNotDiscarded -> onExitOfFailMessageNotDiscarded()
            is SendNamelistOverHttpState.FailNamelistNeverArrived -> onExitOfFailNamelistNeverArrived()
            is SendNamelistOverHttpState.FailNamelistNotPosted -> onExitOfFailNamelistNotPosted()
            is SendNamelistOverHttpState.FailNoNamelistError -> onExitOfFailNoNamelistError()
            is SendNamelistOverHttpState.MapPhase -> onExitOfMapPhase()
            is SendNamelistOverHttpState.MapVerdict -> onExitOfMapVerdict()
            is SendNamelistOverHttpState.Pass -> onExitOfPass()
        }
    }


    private fun onExitOfDiscardPhase() {
                // SCE-MAP: send_namelist_over_http.scxml:95 :: discardPhase :: _state_body
    }

    private fun onExitOfFailMessageNotDiscarded() {
                // SCE-MAP: send_namelist_over_http.scxml:118 :: failMessageNotDiscarded :: _state_body
    }

    private fun onExitOfFailNamelistNeverArrived() {
                // SCE-MAP: send_namelist_over_http.scxml:116 :: failNamelistNeverArrived :: _state_body
    }

    private fun onExitOfFailNamelistNotPosted() {
                // SCE-MAP: send_namelist_over_http.scxml:117 :: failNamelistNotPosted :: _state_body
    }

    private fun onExitOfFailNoNamelistError() {
                // SCE-MAP: send_namelist_over_http.scxml:119 :: failNoNamelistError :: _state_body
    }

    private fun onExitOfMapPhase() {
                // SCE-MAP: send_namelist_over_http.scxml:71 :: mapPhase :: _state_body
    }

    private fun onExitOfMapVerdict() {
                // SCE-MAP: send_namelist_over_http.scxml:88 :: mapVerdict :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: send_namelist_over_http.scxml:115 :: pass :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: send_namelist_over_http.scxml:51 :: _machine
    override fun executeTransitionContent(source: SendNamelistOverHttpState, transitionIndex: Int) {
        when (source) {
            is SendNamelistOverHttpState.DiscardPhase -> transitionContentOfDiscardPhase(transitionIndex)
            is SendNamelistOverHttpState.MapPhase -> transitionContentOfMapPhase(transitionIndex)
            else -> {}
        }
    }


    // The content of `discardPhase`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfDiscardPhase(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfDiscardPhaseAt0()
            else -> {}
        }
    }


    private fun transitionContentOfDiscardPhaseAt0() {
                // SCE-MAP: send_namelist_over_http.scxml:106 :: discardPhase :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("sawNamelistError", "sawNamelistError"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
    }

    // The content of `mapPhase`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfMapPhase(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfMapPhaseAt0()
            else -> {}
        }
    }


    private fun transitionContentOfMapPhaseAt0() {
                // SCE-MAP: send_namelist_over_http.scxml:82 :: mapPhase :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("echoed", "echoed"), com.sce.runtime.ScriptSource.lua("_event.data.Var1", "_event.data.Var1"))) {
                return
            }
    }
}
