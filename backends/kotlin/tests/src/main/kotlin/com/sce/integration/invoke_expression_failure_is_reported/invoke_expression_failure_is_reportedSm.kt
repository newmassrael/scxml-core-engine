// SCE-GENERATED — DO NOT EDIT
// source-hash: c13fc11d9e6b67c63b67dbeb6e7f8a2510d3fe8eb6d1c2b86bb43bf5477e7518
// source: invoke_expression_failure_is_reported.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/invoke_expression_failure_is_reported/invoke_expression_failure_is_reported.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: invoke_expression_failure_is_reported.scxml:38 :: _machine

package com.sce.integration.invoke_expression_failure_is_reported

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface InvokeExpressionFailureIsReportedState : State {
    data object Fail : InvokeExpressionFailureIsReportedState
    data object Pass : InvokeExpressionFailureIsReportedState
    data object Probe : InvokeExpressionFailureIsReportedState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface InvokeExpressionFailureIsReportedEvent : Event {
    sealed interface Done : InvokeExpressionFailureIsReportedEvent {
        data object Invoke : Done
    }
    sealed interface Error : InvokeExpressionFailureIsReportedEvent {
        data object Execution : Error
    }
}
// --- State Machine (W3C SCXML) ---

class InvokeExpressionFailureIsReportedStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<InvokeExpressionFailureIsReportedState, InvokeExpressionFailureIsReportedEvent>(scriptEngine) {

    override val initialState: InvokeExpressionFailureIsReportedState = InvokeExpressionFailureIsReportedState.Probe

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
    override fun isFinalState(state: InvokeExpressionFailureIsReportedState): Boolean = when (state) {
        is InvokeExpressionFailureIsReportedState.Fail -> true
        is InvokeExpressionFailureIsReportedState.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<InvokeExpressionFailureIsReportedState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<InvokeExpressionFailureIsReportedState, HistoryId>> =
            listOf(StateTarget(InvokeExpressionFailureIsReportedState.Probe))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: probe's transition 0, as the microstep reads it.
        val transitionProbeAt0 = EnabledTransition<InvokeExpressionFailureIsReportedState, HistoryId>(
            InvokeExpressionFailureIsReportedState.Probe,
            listOf(StateTarget(InvokeExpressionFailureIsReportedState.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: probe's transition 1, as the microstep reads it.
        val transitionProbeAt1 = EnabledTransition<InvokeExpressionFailureIsReportedState, HistoryId>(
            InvokeExpressionFailureIsReportedState.Probe,
            listOf(StateTarget(InvokeExpressionFailureIsReportedState.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): InvokeExpressionFailureIsReportedState? = when (stateId) {
        "fail" -> InvokeExpressionFailureIsReportedState.Fail
        "pass" -> InvokeExpressionFailureIsReportedState.Pass
        "probe" -> InvokeExpressionFailureIsReportedState.Probe
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: InvokeExpressionFailureIsReportedState): String = when (state) {
        is InvokeExpressionFailureIsReportedState.Fail -> "fail"
        is InvokeExpressionFailureIsReportedState.Pass -> "pass"
        is InvokeExpressionFailureIsReportedState.Probe -> "probe"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: InvokeExpressionFailureIsReportedState): Int = when (state) {
        is InvokeExpressionFailureIsReportedState.Fail -> 2
        is InvokeExpressionFailureIsReportedState.Pass -> 1
        is InvokeExpressionFailureIsReportedState.Probe -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): InvokeExpressionFailureIsReportedEvent? = when (name) {
        "done.invoke" -> InvokeExpressionFailureIsReportedEvent.Done.Invoke
        "error.execution" -> InvokeExpressionFailureIsReportedEvent.Error.Execution
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: InvokeExpressionFailureIsReportedEvent): String? = when (event) {
        is InvokeExpressionFailureIsReportedEvent.Done.Invoke -> "done.invoke"
        is InvokeExpressionFailureIsReportedEvent.Error.Execution -> "error.execution"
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
            "invoke_expression_failure_is_reported",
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
        // §scxml-6.4: 'target' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "target", InvokeExpressionFailureIsReportedEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'target' with expr
            try {
                engine.setVariable(sid, "target", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("nil", "null")))
            } catch (e: Exception) {
                raisePlatformError(InvokeExpressionFailureIsReportedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='target'> expr failed to evaluate")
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
            raisePlatformError(InvokeExpressionFailureIsReportedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(InvokeExpressionFailureIsReportedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(InvokeExpressionFailureIsReportedEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(InvokeExpressionFailureIsReportedEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: InvokeExpressionFailureIsReportedEvent) {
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
    override fun bindCurrentEvent(event: InvokeExpressionFailureIsReportedEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: InvokeExpressionFailureIsReportedState, event: InvokeExpressionFailureIsReportedEvent?): EnabledTransition<InvokeExpressionFailureIsReportedState, HistoryId>? = when (state) {
        is InvokeExpressionFailureIsReportedState.Probe -> firstEnabledTransitionOfProbe(state, event)
        else -> null
    }


    // probe's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfProbe(state: InvokeExpressionFailureIsReportedState, event: InvokeExpressionFailureIsReportedEvent?): EnabledTransition<InvokeExpressionFailureIsReportedState, HistoryId>? = when {
        event is InvokeExpressionFailureIsReportedEvent.Error.Execution -> TransitionsPart0.transitionProbeAt0
        event is InvokeExpressionFailureIsReportedEvent.Done.Invoke -> TransitionsPart0.transitionProbeAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: invoke_expression_failure_is_reported.scxml:38 :: _machine
    override fun onEntry(state: InvokeExpressionFailureIsReportedState, isDefaultEntry: Boolean) {
        when (state) {
            is InvokeExpressionFailureIsReportedState.Fail -> onEntryOfFail()
            is InvokeExpressionFailureIsReportedState.Pass -> onEntryOfPass()
            is InvokeExpressionFailureIsReportedState.Probe -> onEntryOfProbe()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: invoke_expression_failure_is_reported.scxml:50 :: fail :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: invoke_expression_failure_is_reported.scxml:49 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfProbe() {
                // SCE-MAP: invoke_expression_failure_is_reported.scxml:44 :: probe :: _state_body
                // W3C SCXML 6.4: Defer the hybrid invoke until macrostep end. `deferStaticInvoke`
                // starts it — for entering the state and for a restore alike, so the two
                // cannot start it differently.
                deferStaticInvoke("_invoke_0", InvokeExpressionFailureIsReportedState.Probe)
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
    private fun deferStaticInvoke(invokeId: String, state: InvokeExpressionFailureIsReportedState) {
        when (invokeId) {
            "_invoke_0" -> startInvokeOfProbeAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfProbeAt0(state: InvokeExpressionFailureIsReportedState) {
                // W3C SCXML 6.4: Hybrid invoke — runtime expression evaluation + dynamic child
                // C++ parity: StateMachine::createFromSCXMLString() / FileLoadingHelper::loadScxmlFile()
                run {
                    // docs/adr/0045: the platform part of the id is the number of
                    // this start, so the id comes from the tree alone.
                    val generatedInvokeId = "probe.${nextInvokeStart("_invoke_0")}._invoke_0"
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
                                eng.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("target.path", "target.path"))?.toString()
                            } catch (_: Exception) {
                                null
                            }
                            if (filePath == null) {
                                raisePlatformError(InvokeExpressionFailureIsReportedEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke srcexpr='target.path'> could not be evaluated")
                                return@deferInvoke
                            }
                            // §scxml-6.4: the child is the build-time stub, as on
                            // every other AOT backend. `filePath` is not consulted:
                            // the clause this arm answers is that the expression
                            // evaluates, and what the value NAMES is a residue this
                            // path does not honour (SCE_ACCEPTED_SUBSET.md §2.13).
                            @Suppress("UNUSED_VARIABLE") val _evaluated = filePath
                            // docs/adr/0045: the child takes its id where it is built.
                            val childSM = adoptChild(InvokeExpressionFailureIsReportedHybrid0StateMachine(), generatedInvokeId)

                            startInvoke("_invoke_0", childSM, false, InvokeExpressionFailureIsReportedEvent.Done.Invoke, "", generatedInvokeId, "", "invoke_expression_failure_is_reported_hybrid0", "_invoke_0")
                        } catch (_: Exception) {
                            // W3C SCXML 6.4: the child could not be started. Evaluation
                            // failure no longer reaches here — it has its own raise above,
                            // under the one wording every emitter uses for that fact.
                            raisePlatformError(InvokeExpressionFailureIsReportedEvent.Error.Execution, ErrorReason.INVOKE_CHILD_INIT_FAILED, "<invoke> could not start a child")
                        }
                    }
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: invoke_expression_failure_is_reported.scxml:38 :: _machine
    override fun onExit(state: InvokeExpressionFailureIsReportedState) {
        when (state) {
            is InvokeExpressionFailureIsReportedState.Fail -> onExitOfFail()
            is InvokeExpressionFailureIsReportedState.Pass -> onExitOfPass()
            is InvokeExpressionFailureIsReportedState.Probe -> onExitOfProbe()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: invoke_expression_failure_is_reported.scxml:50 :: fail :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: invoke_expression_failure_is_reported.scxml:49 :: pass :: _state_body
    }

    private fun onExitOfProbe() {
                // SCE-MAP: invoke_expression_failure_is_reported.scxml:44 :: probe :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(InvokeExpressionFailureIsReportedState.Probe)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("_invoke_0")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: invoke_expression_failure_is_reported.scxml:38 :: _machine
    override fun executeTransitionContent(source: InvokeExpressionFailureIsReportedState, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
