// SCE-GENERATED — DO NOT EDIT
// source-hash: 34a3aa3a202a7ed359ee0ab4d1bade13a9630715ad1b32496ec4d19b29db3f4f
// source: invoke_candidate_selects_the_child.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/invoke_candidate_selects_the_child/invoke_candidate_selects_the_child.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: invoke_candidate_selects_the_child.scxml:34 :: _machine

package com.sce.integration.invoke_candidate_selects_the_child

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface InvokeCandidateSelectsTheChildState : State {
    data object NoChild : InvokeCandidateSelectsTheChildState
    data object Pass : InvokeCandidateSelectsTheChildState
    data object Probe : InvokeCandidateSelectsTheChildState
    data object WrongChild : InvokeCandidateSelectsTheChildState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface InvokeCandidateSelectsTheChildEvent : Event {
    sealed interface Error : InvokeCandidateSelectsTheChildEvent {
        data object Execution : Error
    }
    sealed interface From : InvokeCandidateSelectsTheChildEvent {
        data object Chosen : From
        data object Other : From
    }
}
// --- State Machine (W3C SCXML) ---

class InvokeCandidateSelectsTheChildStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<InvokeCandidateSelectsTheChildState, InvokeCandidateSelectsTheChildEvent>(scriptEngine) {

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

    override val initialState: InvokeCandidateSelectsTheChildState = InvokeCandidateSelectsTheChildState.Probe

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
    override fun isFinalState(state: InvokeCandidateSelectsTheChildState): Boolean = when (state) {
        is InvokeCandidateSelectsTheChildState.NoChild -> true
        is InvokeCandidateSelectsTheChildState.Pass -> true
        is InvokeCandidateSelectsTheChildState.WrongChild -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<InvokeCandidateSelectsTheChildState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<InvokeCandidateSelectsTheChildState, HistoryId>> =
            listOf(StateTarget(InvokeCandidateSelectsTheChildState.Probe))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: probe's transition 0, as the microstep reads it.
        val transitionProbeAt0 = EnabledTransition<InvokeCandidateSelectsTheChildState, HistoryId>(
            InvokeCandidateSelectsTheChildState.Probe,
            listOf(StateTarget(InvokeCandidateSelectsTheChildState.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: probe's transition 1, as the microstep reads it.
        val transitionProbeAt1 = EnabledTransition<InvokeCandidateSelectsTheChildState, HistoryId>(
            InvokeCandidateSelectsTheChildState.Probe,
            listOf(StateTarget(InvokeCandidateSelectsTheChildState.WrongChild)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: probe's transition 2, as the microstep reads it.
        val transitionProbeAt2 = EnabledTransition<InvokeCandidateSelectsTheChildState, HistoryId>(
            InvokeCandidateSelectsTheChildState.Probe,
            listOf(StateTarget(InvokeCandidateSelectsTheChildState.NoChild)),
            2,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): InvokeCandidateSelectsTheChildState? = when (stateId) {
        "noChild" -> InvokeCandidateSelectsTheChildState.NoChild
        "pass" -> InvokeCandidateSelectsTheChildState.Pass
        "probe" -> InvokeCandidateSelectsTheChildState.Probe
        "wrongChild" -> InvokeCandidateSelectsTheChildState.WrongChild
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: InvokeCandidateSelectsTheChildState): String = when (state) {
        is InvokeCandidateSelectsTheChildState.NoChild -> "noChild"
        is InvokeCandidateSelectsTheChildState.Pass -> "pass"
        is InvokeCandidateSelectsTheChildState.Probe -> "probe"
        is InvokeCandidateSelectsTheChildState.WrongChild -> "wrongChild"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: InvokeCandidateSelectsTheChildState): Int = when (state) {
        is InvokeCandidateSelectsTheChildState.NoChild -> 3
        is InvokeCandidateSelectsTheChildState.Pass -> 1
        is InvokeCandidateSelectsTheChildState.Probe -> 0
        is InvokeCandidateSelectsTheChildState.WrongChild -> 2
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): InvokeCandidateSelectsTheChildEvent? = when (name) {
        "error.execution" -> InvokeCandidateSelectsTheChildEvent.Error.Execution
        "from.chosen" -> InvokeCandidateSelectsTheChildEvent.From.Chosen
        "from.other" -> InvokeCandidateSelectsTheChildEvent.From.Other
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: InvokeCandidateSelectsTheChildEvent): String? = when (event) {
        is InvokeCandidateSelectsTheChildEvent.Error.Execution -> "error.execution"
        is InvokeCandidateSelectsTheChildEvent.From.Chosen -> "from.chosen"
        is InvokeCandidateSelectsTheChildEvent.From.Other -> "from.other"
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
            "invoke_candidate_selects_the_child",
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
        if (!declareHandedValue(engine, sid, "pick", InvokeCandidateSelectsTheChildEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'pick' with expr
            try {
                engine.setVariable(sid, "pick", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"file:chosen.scxml\"", "'file:chosen.scxml'")))
            } catch (e: Exception) {
                raisePlatformError(InvokeCandidateSelectsTheChildEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='pick'> expr failed to evaluate")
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
            raisePlatformError(InvokeCandidateSelectsTheChildEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(InvokeCandidateSelectsTheChildEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(InvokeCandidateSelectsTheChildEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(InvokeCandidateSelectsTheChildEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: InvokeCandidateSelectsTheChildEvent) {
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
    override fun bindCurrentEvent(event: InvokeCandidateSelectsTheChildEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: InvokeCandidateSelectsTheChildState, event: InvokeCandidateSelectsTheChildEvent?): EnabledTransition<InvokeCandidateSelectsTheChildState, HistoryId>? = when (state) {
        is InvokeCandidateSelectsTheChildState.Probe -> firstEnabledTransitionOfProbe(state, event)
        else -> null
    }


    // probe's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfProbe(state: InvokeCandidateSelectsTheChildState, event: InvokeCandidateSelectsTheChildEvent?): EnabledTransition<InvokeCandidateSelectsTheChildState, HistoryId>? = when {
        event is InvokeCandidateSelectsTheChildEvent.From.Chosen -> TransitionsPart0.transitionProbeAt0
        event is InvokeCandidateSelectsTheChildEvent.From.Other -> TransitionsPart0.transitionProbeAt1
        event is InvokeCandidateSelectsTheChildEvent.Error.Execution -> TransitionsPart0.transitionProbeAt2
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: invoke_candidate_selects_the_child.scxml:34 :: _machine
    override fun onEntry(state: InvokeCandidateSelectsTheChildState, isDefaultEntry: Boolean) {
        when (state) {
            is InvokeCandidateSelectsTheChildState.NoChild -> onEntryOfNoChild()
            is InvokeCandidateSelectsTheChildState.Pass -> onEntryOfPass()
            is InvokeCandidateSelectsTheChildState.Probe -> onEntryOfProbe()
            is InvokeCandidateSelectsTheChildState.WrongChild -> onEntryOfWrongChild()
        }
    }


    private fun onEntryOfNoChild() {
                // SCE-MAP: invoke_candidate_selects_the_child.scxml:55 :: noChild :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: invoke_candidate_selects_the_child.scxml:48 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfProbe() {
                // SCE-MAP: invoke_candidate_selects_the_child.scxml:41 :: probe :: _state_body
                // W3C SCXML 6.4: Defer the hybrid invoke until macrostep end. `deferStaticInvoke`
                // starts it — for entering the state and for a restore alike, so the two
                // cannot start it differently.
                deferStaticInvoke("_invoke_0", InvokeCandidateSelectsTheChildState.Probe)
    }

    private fun onEntryOfWrongChild() {
                // SCE-MAP: invoke_candidate_selects_the_child.scxml:54 :: wrongChild :: _state_body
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
    private fun deferStaticInvoke(invokeId: String, state: InvokeCandidateSelectsTheChildState) {
        when (invokeId) {
            "_invoke_0" -> startInvokeOfProbeAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfProbeAt0(state: InvokeCandidateSelectsTheChildState) {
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
                                eng.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("pick", "pick"))?.toString()
                            } catch (_: Exception) {
                                null
                            }
                            if (filePath == null) {
                                raisePlatformError(InvokeCandidateSelectsTheChildEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke srcexpr='pick'> could not be evaluated")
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
                                "chosen" -> adoptChild(ChosenStateMachine(), generatedInvokeId)
                                "other" -> adoptChild(OtherStateMachine(), generatedInvokeId)
                                else -> {
                                    // The failure the Interpreter reports when a
                                    // document will not load: nothing to create.
                                    raisePlatformError(InvokeCandidateSelectsTheChildEvent.Error.Execution, ErrorReason.INVOKE_SRC_NOT_FOUND, "<invoke srcexpr='pick'> evaluated to a document it did not declare")
                                    return@deferInvoke
                                }
                            }

                            startInvoke("_invoke_0", childSM, false, null, "", generatedInvokeId, __sceSelected, __sceSelected, "_invoke_0")
                        } catch (_: Exception) {
                            // W3C SCXML 6.4: the child could not be started. Evaluation
                            // failure no longer reaches here — it has its own raise above,
                            // under the one wording every emitter uses for that fact.
                            raisePlatformError(InvokeCandidateSelectsTheChildEvent.Error.Execution, ErrorReason.INVOKE_CHILD_INIT_FAILED, "<invoke> could not start a child")
                        }
                    }
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: invoke_candidate_selects_the_child.scxml:34 :: _machine
    override fun onExit(state: InvokeCandidateSelectsTheChildState) {
        when (state) {
            is InvokeCandidateSelectsTheChildState.NoChild -> onExitOfNoChild()
            is InvokeCandidateSelectsTheChildState.Pass -> onExitOfPass()
            is InvokeCandidateSelectsTheChildState.Probe -> onExitOfProbe()
            is InvokeCandidateSelectsTheChildState.WrongChild -> onExitOfWrongChild()
        }
    }


    private fun onExitOfNoChild() {
                // SCE-MAP: invoke_candidate_selects_the_child.scxml:55 :: noChild :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: invoke_candidate_selects_the_child.scxml:48 :: pass :: _state_body
    }

    private fun onExitOfProbe() {
                // SCE-MAP: invoke_candidate_selects_the_child.scxml:41 :: probe :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(InvokeCandidateSelectsTheChildState.Probe)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("_invoke_0")
    }

    private fun onExitOfWrongChild() {
                // SCE-MAP: invoke_candidate_selects_the_child.scxml:54 :: wrongChild :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: invoke_candidate_selects_the_child.scxml:34 :: _machine
    override fun executeTransitionContent(source: InvokeCandidateSelectsTheChildState, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
