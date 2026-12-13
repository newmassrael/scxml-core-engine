// SCE-GENERATED — DO NOT EDIT
// source-hash: a9b3d7b7ea8a5bd6001a98d04817a6efb870e7f83add64eb3bb769017877144d
// source: invoke_param_seeds_declared_child_data.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/invoke_param_seeds_declared_child_data/invoke_param_seeds_declared_child_data.scxml#inv_shadow
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: invoke_param_seeds_declared_child_data.scxml:96 :: _machine

package com.sce.integration.invoke_param_seeds_declared_child_data

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState : State {
    data object Done : InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState
    data object Report : InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent : Event {
    sealed interface Error : InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent {
        data object Communication : Error
        data object Execution : Error
    }
    sealed interface Seed : InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent {
        data object Missing : Seed
        data object Ok : Seed
        data object Shadowed : Seed
    }
}
// --- State Machine (W3C SCXML) ---

class InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `seen` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `seen` was assigned a value of another type, or the engine refused.
     */
    fun seen(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "seen")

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

    override val initialState: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState = InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = false

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = true

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState): Boolean = when (state) {
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, HistoryId>> =
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: report's transition 0, as the microstep reads it.
        val transitionReportAt0 = EnabledTransition<InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Done)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: report's transition 1, as the microstep reads it.
        val transitionReportAt1 = EnabledTransition<InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Done)),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: report's transition 2, as the microstep reads it.
        val transitionReportAt2 = EnabledTransition<InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, HistoryId>(
            InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report,
            listOf(StateTarget(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Done)),
            2,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState? = when (stateId) {
        "done" -> InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Done
        "report" -> InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState): String = when (state) {
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Done -> "done"
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report -> "report"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState): Int = when (state) {
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Done -> 1
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent? = when (name) {
        "error.communication" -> InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Communication
        "error.execution" -> InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution
        "seed.missing" -> InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Seed.Missing
        "seed.ok" -> InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Seed.Ok
        "seed.shadowed" -> InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Seed.Shadowed
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent): String? = when (event) {
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Communication -> "error.communication"
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution -> "error.execution"
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Seed.Missing -> "seed.missing"
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Seed.Ok -> "seed.ok"
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Seed.Shadowed -> "seed.shadowed"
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
            "invoke_param_seeds_declared_child_data__sce_synth_invoke__inv_shadow",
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
        // §scxml-6.4: 'seen' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "seen", InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'seen' with expr
            try {
                engine.setVariable(sid, "seen", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"unset\"", "'unset'")))
            } catch (e: Exception) {
                raisePlatformError(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='seen'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'token' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "token", InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'token' with expr
            try {
                engine.setVariable(sid, "token", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"child\"", "'child'")))
            } catch (e: Exception) {
                raisePlatformError(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='token'> expr failed to evaluate")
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
            raisePlatformError(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent) {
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
    override fun bindCurrentEvent(event: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, event: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent?): EnabledTransition<InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, HistoryId>? = when (state) {
        is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report -> firstEnabledTransitionOfReport(state, event)
        else -> null
    }


    // report's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfReport(state: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, event: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent?): EnabledTransition<InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, HistoryId>? = when {
        event == null && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(seen == \"parent\")", "seen === 'parent'")) -> TransitionsPart0.transitionReportAt0
        event == null && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(seen == \"child\")", "seen === 'child'")) -> TransitionsPart0.transitionReportAt1
        event == null -> TransitionsPart0.transitionReportAt2
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:96 :: _machine
    override fun onEntry(state: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, isDefaultEntry: Boolean) {
        when (state) {
            is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Done -> onEntryOfDone()
            is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report -> onEntryOfReport()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:113 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfReport() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:102 :: report :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:96 :: _machine
    override fun onExit(state: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState) {
        when (state) {
            is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Done -> onExitOfDone()
            is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report -> onExitOfReport()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:113 :: done :: _state_body
    }

    private fun onExitOfReport() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:102 :: report :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:96 :: _machine
    override fun executeTransitionContent(source: InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState, transitionIndex: Int) {
        when (source) {
            is InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowState.Report -> transitionContentOfReport(transitionIndex)
            else -> {}
        }
    }


    // The content of `report`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfReport(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfReportAt0()
            1 -> transitionContentOfReportAt1()
            2 -> transitionContentOfReportAt2()
            else -> {}
        }
    }


    private fun transitionContentOfReportAt0() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:103 :: report :: _transition_0


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_0")
                return@send true
            }
            toParent("seed.ok", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfReportAt1() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:106 :: report :: _transition_1


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_1")
                return@send true
            }
            toParent("seed.shadowed", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfReportAt2() {
                // SCE-MAP: invoke_param_seeds_declared_child_data.scxml:109 :: report :: _transition_2


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(InvokeParamSeedsDeclaredChildDataSceSynthInvokeInvShadowEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_2")
                return@send true
            }
            toParent("seed.missing", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }
}
