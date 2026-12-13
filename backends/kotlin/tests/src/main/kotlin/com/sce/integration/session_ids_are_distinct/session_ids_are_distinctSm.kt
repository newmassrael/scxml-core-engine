// SCE-GENERATED — DO NOT EDIT
// source-hash: 72e5f6add40450019fedf97192aa7f8b2b99f0983d778103d9af035fcb5f7cfa
// source: session_ids_are_distinct.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/session_ids_are_distinct/session_ids_are_distinct.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: session_ids_are_distinct.scxml:38 :: _machine

package com.sce.integration.session_ids_are_distinct

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface SessionIdsAreDistinctState : State {
    data object Fail : SessionIdsAreDistinctState
    data object OneSeen : SessionIdsAreDistinctState
    data object Pass : SessionIdsAreDistinctState
    data object Phase : SessionIdsAreDistinctState
    data object Waiting : SessionIdsAreDistinctState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface SessionIdsAreDistinctEvent : Event {
    sealed interface Done : SessionIdsAreDistinctEvent {
        data object Invoke : Done
    }
    sealed interface Error : SessionIdsAreDistinctEvent {
        data object Execution : Error
    }
    data object FromChild : SessionIdsAreDistinctEvent
}
// --- State Machine (W3C SCXML) ---

class SessionIdsAreDistinctStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<SessionIdsAreDistinctState, SessionIdsAreDistinctEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `firstSid` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `firstSid` was assigned a value of another type, or the engine refused.
     */
    fun firstSid(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "firstSid")

    /**
     * §scxml-5.3: what the `readBackProbe` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `readBackProbe` was assigned a value of another type, or the engine refused.
     *
     * The value as JSON text, serialised by the engine's own `JSON.stringify`
     * (§scxml-B-2) so the key order is the document's.
     */
    fun readBackProbe(): String? =
        com.sce.runtime.DatamodelRead.readJson(scriptEngine, scriptSessionId, "readBackProbe")

    override val initialState: SessionIdsAreDistinctState = SessionIdsAreDistinctState.Waiting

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
    override fun parentOf(state: SessionIdsAreDistinctState): SessionIdsAreDistinctState? = when (state) {
        is SessionIdsAreDistinctState.OneSeen -> SessionIdsAreDistinctState.Phase
        is SessionIdsAreDistinctState.Waiting -> SessionIdsAreDistinctState.Phase
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: SessionIdsAreDistinctState): Boolean = when (state) {
        is SessionIdsAreDistinctState.Phase -> true
        else -> false
    }


    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: SessionIdsAreDistinctState): Boolean = when (state) {
        is SessionIdsAreDistinctState.Fail -> true
        is SessionIdsAreDistinctState.Pass -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: SessionIdsAreDistinctState): List<SessionIdsAreDistinctState> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: SessionIdsAreDistinctState): List<EntryTarget<SessionIdsAreDistinctState, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<SessionIdsAreDistinctState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val childStates: Map<SessionIdsAreDistinctState, List<SessionIdsAreDistinctState>> = LinkedHashMap<SessionIdsAreDistinctState, List<SessionIdsAreDistinctState>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<SessionIdsAreDistinctState, List<SessionIdsAreDistinctState>>) {
            table[SessionIdsAreDistinctState.Phase] = listOf(SessionIdsAreDistinctState.Waiting, SessionIdsAreDistinctState.OneSeen)
        }


        val initialTargets: Map<SessionIdsAreDistinctState, List<EntryTarget<SessionIdsAreDistinctState, HistoryId>>> = LinkedHashMap<SessionIdsAreDistinctState, List<EntryTarget<SessionIdsAreDistinctState, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<SessionIdsAreDistinctState, List<EntryTarget<SessionIdsAreDistinctState, HistoryId>>>) {
            table[SessionIdsAreDistinctState.Phase] = listOf(StateTarget(SessionIdsAreDistinctState.Waiting))
        }


        val documentInitialTargetList: List<EntryTarget<SessionIdsAreDistinctState, HistoryId>> =
            listOf(StateTarget(SessionIdsAreDistinctState.Phase))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: one_seen's transition 0, as the microstep reads it.
        val transitionOneSeenAt0 = EnabledTransition<SessionIdsAreDistinctState, HistoryId>(
            SessionIdsAreDistinctState.OneSeen,
            listOf(StateTarget(SessionIdsAreDistinctState.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: one_seen's transition 1, as the microstep reads it.
        val transitionOneSeenAt1 = EnabledTransition<SessionIdsAreDistinctState, HistoryId>(
            SessionIdsAreDistinctState.OneSeen,
            listOf(StateTarget(SessionIdsAreDistinctState.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: waiting's transition 0, as the microstep reads it.
        val transitionWaitingAt0 = EnabledTransition<SessionIdsAreDistinctState, HistoryId>(
            SessionIdsAreDistinctState.Waiting,
            listOf(StateTarget(SessionIdsAreDistinctState.OneSeen)),
            0,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): SessionIdsAreDistinctState? = when (stateId) {
        "fail" -> SessionIdsAreDistinctState.Fail
        "one_seen" -> SessionIdsAreDistinctState.OneSeen
        "pass" -> SessionIdsAreDistinctState.Pass
        "phase" -> SessionIdsAreDistinctState.Phase
        "waiting" -> SessionIdsAreDistinctState.Waiting
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: SessionIdsAreDistinctState): String = when (state) {
        is SessionIdsAreDistinctState.Fail -> "fail"
        is SessionIdsAreDistinctState.OneSeen -> "one_seen"
        is SessionIdsAreDistinctState.Pass -> "pass"
        is SessionIdsAreDistinctState.Phase -> "phase"
        is SessionIdsAreDistinctState.Waiting -> "waiting"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: SessionIdsAreDistinctState): Int = when (state) {
        is SessionIdsAreDistinctState.Fail -> 4
        is SessionIdsAreDistinctState.OneSeen -> 2
        is SessionIdsAreDistinctState.Pass -> 3
        is SessionIdsAreDistinctState.Phase -> 0
        is SessionIdsAreDistinctState.Waiting -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): SessionIdsAreDistinctEvent? = when (name) {
        "done.invoke" -> SessionIdsAreDistinctEvent.Done.Invoke
        "error.execution" -> SessionIdsAreDistinctEvent.Error.Execution
        "fromChild" -> SessionIdsAreDistinctEvent.FromChild
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: SessionIdsAreDistinctEvent): String? = when (event) {
        is SessionIdsAreDistinctEvent.Done.Invoke -> "done.invoke"
        is SessionIdsAreDistinctEvent.Error.Execution -> "error.execution"
        is SessionIdsAreDistinctEvent.FromChild -> "fromChild"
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
            "session_ids_are_distinct",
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
        // §scxml-6.4: 'firstSid' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "firstSid", SessionIdsAreDistinctEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'firstSid' with expr
            try {
                engine.setVariable(sid, "firstSid", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"\"", "''")))
            } catch (e: Exception) {
                raisePlatformError(SessionIdsAreDistinctEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='firstSid'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'readBackProbe' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "readBackProbe", SessionIdsAreDistinctEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'readBackProbe' with expr
            try {
                engine.setVariable(sid, "readBackProbe", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("{{[\"name\"] = \"first\", [\"keys\"] = \"Escape\"}, {[\"name\"] = \"second\"}}", "[{ name: 'first', keys: 'Escape' }, { name: 'second' }]")))
            } catch (e: Exception) {
                raisePlatformError(SessionIdsAreDistinctEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='readBackProbe'> expr failed to evaluate")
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
            raisePlatformError(SessionIdsAreDistinctEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(SessionIdsAreDistinctEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(SessionIdsAreDistinctEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(SessionIdsAreDistinctEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: SessionIdsAreDistinctEvent) {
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
    override fun bindCurrentEvent(event: SessionIdsAreDistinctEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: SessionIdsAreDistinctState, event: SessionIdsAreDistinctEvent?): EnabledTransition<SessionIdsAreDistinctState, HistoryId>? = when (state) {
        is SessionIdsAreDistinctState.OneSeen -> firstEnabledTransitionOfOneSeen(state, event)
        is SessionIdsAreDistinctState.Waiting -> firstEnabledTransitionOfWaiting(state, event)
        else -> null
    }


    // one_seen's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfOneSeen(state: SessionIdsAreDistinctState, event: SessionIdsAreDistinctEvent?): EnabledTransition<SessionIdsAreDistinctState, HistoryId>? = when {
        event is SessionIdsAreDistinctEvent.FromChild && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(_event.data.sid, firstSid))", "_event.data.sid != firstSid")) -> TransitionsPart0.transitionOneSeenAt0
        event is SessionIdsAreDistinctEvent.FromChild -> TransitionsPart0.transitionOneSeenAt1
        else -> null
    }


    // waiting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWaiting(state: SessionIdsAreDistinctState, event: SessionIdsAreDistinctEvent?): EnabledTransition<SessionIdsAreDistinctState, HistoryId>? = when {
        event is SessionIdsAreDistinctEvent.FromChild -> TransitionsPart0.transitionWaitingAt0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: session_ids_are_distinct.scxml:38 :: _machine
    override fun onEntry(state: SessionIdsAreDistinctState, isDefaultEntry: Boolean) {
        when (state) {
            is SessionIdsAreDistinctState.Fail -> onEntryOfFail()
            is SessionIdsAreDistinctState.OneSeen -> onEntryOfOneSeen()
            is SessionIdsAreDistinctState.Pass -> onEntryOfPass()
            is SessionIdsAreDistinctState.Phase -> onEntryOfPhase()
            is SessionIdsAreDistinctState.Waiting -> onEntryOfWaiting()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: session_ids_are_distinct.scxml:116 :: fail :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfOneSeen() {
                // SCE-MAP: session_ids_are_distinct.scxml:109 :: one_seen :: _state_body
    }

    private fun onEntryOfPass() {
                // SCE-MAP: session_ids_are_distinct.scxml:115 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPhase() {
                // SCE-MAP: session_ids_are_distinct.scxml:70 :: phase :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv_a", SessionIdsAreDistinctState.Phase)
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("inv_b", SessionIdsAreDistinctState.Phase)
    }

    private fun onEntryOfWaiting() {
                // SCE-MAP: session_ids_are_distinct.scxml:100 :: waiting :: _state_body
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
    private fun deferStaticInvoke(invokeId: String, state: SessionIdsAreDistinctState) {
        when (invokeId) {
            "inv_a" -> startInvokeOfPhaseAt0(state)
            "inv_b" -> startInvokeOfPhaseAt1(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfPhaseAt0(state: SessionIdsAreDistinctState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "phase.${nextInvokeStart("inv_a")}.inv_a"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(SessionIdsAreDistinctSceSynthInvokeInvAStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv_a", childSM, false, SessionIdsAreDistinctEvent.Done.Invoke, "", generatedInvokeId, "", "session_ids_are_distinct__sce_synth_invoke__inv_a", "inv_a")
                }
            }
    }

    private fun startInvokeOfPhaseAt1(state: SessionIdsAreDistinctState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "phase.${nextInvokeStart("inv_b")}.inv_b"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(SessionIdsAreDistinctSceSynthInvokeInvBStateMachine(scriptEngine ?: error("scriptEngine is required for invoke (codegen invariant: parent needs_script_engine == true)")), generatedInvokeId)
                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("inv_b", childSM, false, SessionIdsAreDistinctEvent.Done.Invoke, "", generatedInvokeId, "", "session_ids_are_distinct__sce_synth_invoke__inv_b", "inv_b")
                }
            }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: session_ids_are_distinct.scxml:38 :: _machine
    override fun onExit(state: SessionIdsAreDistinctState) {
        when (state) {
            is SessionIdsAreDistinctState.Fail -> onExitOfFail()
            is SessionIdsAreDistinctState.OneSeen -> onExitOfOneSeen()
            is SessionIdsAreDistinctState.Pass -> onExitOfPass()
            is SessionIdsAreDistinctState.Phase -> onExitOfPhase()
            is SessionIdsAreDistinctState.Waiting -> onExitOfWaiting()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: session_ids_are_distinct.scxml:116 :: fail :: _state_body
    }

    private fun onExitOfOneSeen() {
                // SCE-MAP: session_ids_are_distinct.scxml:109 :: one_seen :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: session_ids_are_distinct.scxml:115 :: pass :: _state_body
    }

    private fun onExitOfPhase() {
                // SCE-MAP: session_ids_are_distinct.scxml:70 :: phase :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(SessionIdsAreDistinctState.Phase)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv_a")
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("inv_b")
    }

    private fun onExitOfWaiting() {
                // SCE-MAP: session_ids_are_distinct.scxml:100 :: waiting :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: session_ids_are_distinct.scxml:38 :: _machine
    override fun executeTransitionContent(source: SessionIdsAreDistinctState, transitionIndex: Int) {
        when (source) {
            is SessionIdsAreDistinctState.Waiting -> transitionContentOfWaiting(transitionIndex)
            else -> {}
        }
    }


    // The content of `waiting`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfWaiting(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfWaitingAt0()
            else -> {}
        }
    }


    private fun transitionContentOfWaitingAt0() {
                // SCE-MAP: session_ids_are_distinct.scxml:101 :: waiting :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("firstSid", "firstSid"), com.sce.runtime.ScriptSource.lua("_event.data.sid", "_event.data.sid"))) {
                return
            }
    }
}
