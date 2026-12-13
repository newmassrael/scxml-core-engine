// SCE-GENERATED — DO NOT EDIT
// source-hash: 7a40d7a412582033feb4526f3896e8a5885911608eff3ee490a884cb8f4f7523
// source: a_peer_named_at_run_time_reaches_the_router.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_peer_named_at_run_time_reaches_the_router/a_peer_named_at_run_time_reaches_the_router.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:20 :: _machine

package com.sce.integration.a_peer_named_at_run_time_reaches_the_router

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface APeerNamedAtRunTimeReachesTheRouterState : State {
    data object Done : APeerNamedAtRunTimeReachesTheRouterState
    data object S0 : APeerNamedAtRunTimeReachesTheRouterState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface APeerNamedAtRunTimeReachesTheRouterEvent : Event {
    sealed interface Error : APeerNamedAtRunTimeReachesTheRouterEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Loopback : APeerNamedAtRunTimeReachesTheRouterEvent
    data object Ping : APeerNamedAtRunTimeReachesTheRouterEvent
}
// --- State Machine (W3C SCXML) ---

class APeerNamedAtRunTimeReachesTheRouterStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<APeerNamedAtRunTimeReachesTheRouterState, APeerNamedAtRunTimeReachesTheRouterEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `peer` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `peer` was assigned a value of another type, or the engine refused.
     */
    fun peer(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "peer")

    /**
     * §scxml-5.3: what the `here` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `here` was assigned a value of another type, or the engine refused.
     */
    fun here(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "here")

    /**
     * §scxml-5.3: what the `refused` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `refused` was assigned a value of another type, or the engine refused.
     */
    fun refused(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "refused")

    /**
     * §scxml-5.3: what the `looped` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `looped` was assigned a value of another type, or the engine refused.
     */
    fun looped(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "looped")

    override val initialState: APeerNamedAtRunTimeReachesTheRouterState = APeerNamedAtRunTimeReachesTheRouterState.S0

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = false

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = false

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: APeerNamedAtRunTimeReachesTheRouterState): Boolean = when (state) {
        is APeerNamedAtRunTimeReachesTheRouterState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<APeerNamedAtRunTimeReachesTheRouterState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<APeerNamedAtRunTimeReachesTheRouterState, HistoryId>> =
            listOf(StateTarget(APeerNamedAtRunTimeReachesTheRouterState.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<APeerNamedAtRunTimeReachesTheRouterState, HistoryId>(
            APeerNamedAtRunTimeReachesTheRouterState.S0,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<APeerNamedAtRunTimeReachesTheRouterState, HistoryId>(
            APeerNamedAtRunTimeReachesTheRouterState.S0,
            listOf(StateTarget(APeerNamedAtRunTimeReachesTheRouterState.Done)),
            1,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): APeerNamedAtRunTimeReachesTheRouterState? = when (stateId) {
        "done" -> APeerNamedAtRunTimeReachesTheRouterState.Done
        "s0" -> APeerNamedAtRunTimeReachesTheRouterState.S0
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: APeerNamedAtRunTimeReachesTheRouterState): String = when (state) {
        is APeerNamedAtRunTimeReachesTheRouterState.Done -> "done"
        is APeerNamedAtRunTimeReachesTheRouterState.S0 -> "s0"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: APeerNamedAtRunTimeReachesTheRouterState): Int = when (state) {
        is APeerNamedAtRunTimeReachesTheRouterState.Done -> 1
        is APeerNamedAtRunTimeReachesTheRouterState.S0 -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): APeerNamedAtRunTimeReachesTheRouterEvent? = when (name) {
        "error.communication" -> APeerNamedAtRunTimeReachesTheRouterEvent.Error.Communication
        "error.execution" -> APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution
        "loopback" -> APeerNamedAtRunTimeReachesTheRouterEvent.Loopback
        "ping" -> APeerNamedAtRunTimeReachesTheRouterEvent.Ping
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: APeerNamedAtRunTimeReachesTheRouterEvent): String? = when (event) {
        is APeerNamedAtRunTimeReachesTheRouterEvent.Error.Communication -> "error.communication"
        is APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution -> "error.execution"
        is APeerNamedAtRunTimeReachesTheRouterEvent.Loopback -> "loopback"
        is APeerNamedAtRunTimeReachesTheRouterEvent.Ping -> "ping"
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
            "a_peer_named_at_run_time_reaches_the_router",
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
        // §scxml-6.4: 'peer' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "peer", APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'peer' with expr
            try {
                engine.setVariable(sid, "peer", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"#hmi\"", "'#hmi'")))
            } catch (e: Exception) {
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='peer'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'here' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "here", APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'here' with expr
            try {
                engine.setVariable(sid, "here", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"#_internal\"", "'#_internal'")))
            } catch (e: Exception) {
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='here'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'refused' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "refused", APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'refused' with expr
            try {
                engine.setVariable(sid, "refused", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='refused'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'looped' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "looped", APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'looped' with expr
            try {
                engine.setVariable(sid, "looped", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='looped'> expr failed to evaluate")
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
            raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: APeerNamedAtRunTimeReachesTheRouterEvent) {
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
    override fun bindCurrentEvent(event: APeerNamedAtRunTimeReachesTheRouterEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: APeerNamedAtRunTimeReachesTheRouterState, event: APeerNamedAtRunTimeReachesTheRouterEvent?): EnabledTransition<APeerNamedAtRunTimeReachesTheRouterState, HistoryId>? = when (state) {
        is APeerNamedAtRunTimeReachesTheRouterState.S0 -> firstEnabledTransitionOfS0(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: APeerNamedAtRunTimeReachesTheRouterState, event: APeerNamedAtRunTimeReachesTheRouterEvent?): EnabledTransition<APeerNamedAtRunTimeReachesTheRouterState, HistoryId>? = when {
        event is APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution -> TransitionsPart0.transitionS0At0
        event is APeerNamedAtRunTimeReachesTheRouterEvent.Loopback -> TransitionsPart0.transitionS0At1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:20 :: _machine
    override fun onEntry(state: APeerNamedAtRunTimeReachesTheRouterState, isDefaultEntry: Boolean) {
        when (state) {
            is APeerNamedAtRunTimeReachesTheRouterState.Done -> onEntryOfDone()
            is APeerNamedAtRunTimeReachesTheRouterState.S0 -> onEntryOfS0()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:45 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:31 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("peer", "peer")))
            } catch (_: Exception) {
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_0")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_0")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_0")
                return@send true
            }
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            if (com.sce.runtime.SendHelper.isMeshTarget(_rt)) {
            // W3C SCXML 6.2.5: "sce:mesh" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "sce:mesh",
                eventName = "ping",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_0",
                eventData = sendData,
                // SCE_MESH.md §mesh-10.7: the invokeid of the event being
                // processed now, carried back out as a W3C child's send to its
                // parent carries it (§scxml-6.4.1).
                invokeId = currentEventMetadata.invokeId
            )
            val hostServed = performHostSend(hostRequest)
            // W3C SCXML 6.2: a declared type with no handler registered is,
            // from the document's side, a processor the platform does not
            // support — the act it asked for was performed by nobody. Same
            // event as an undeclared type, so a wiring mistake cannot read
            // as success.
            if (hostServed == null && !hasEventProcessor("sce:mesh")) {
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_0")
            }
            } else {
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
_rt,
APeerNamedAtRunTimeReachesTheRouterEvent.Ping,
"ping",
                sendData,
0L,
                "__send_0",
                APeerNamedAtRunTimeReachesTheRouterEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_0")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_0")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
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
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("here", "here")))
            } catch (_: Exception) {
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_1")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_1")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_1")
                return@send true
            }
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            if (com.sce.runtime.SendHelper.isMeshTarget(_rt)) {
            // W3C SCXML 6.2.5: "sce:mesh" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "sce:mesh",
                eventName = "loopback",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_1",
                eventData = sendData,
                // SCE_MESH.md §mesh-10.7: the invokeid of the event being
                // processed now, carried back out as a W3C child's send to its
                // parent carries it (§scxml-6.4.1).
                invokeId = currentEventMetadata.invokeId
            )
            val hostServed = performHostSend(hostRequest)
            // W3C SCXML 6.2: a declared type with no handler registered is,
            // from the document's side, a processor the platform does not
            // support — the act it asked for was performed by nobody. Same
            // event as an undeclared type, so a wiring mistake cannot read
            // as success.
            if (hostServed == null && !hasEventProcessor("sce:mesh")) {
                raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_1")
            }
            } else {
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
_rt,
APeerNamedAtRunTimeReachesTheRouterEvent.Loopback,
"loopback",
                sendData,
0L,
                "__send_1",
                APeerNamedAtRunTimeReachesTheRouterEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_1")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(APeerNamedAtRunTimeReachesTheRouterEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_1")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:20 :: _machine
    override fun onExit(state: APeerNamedAtRunTimeReachesTheRouterState) {
        when (state) {
            is APeerNamedAtRunTimeReachesTheRouterState.Done -> onExitOfDone()
            is APeerNamedAtRunTimeReachesTheRouterState.S0 -> onExitOfS0()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:45 :: done :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:31 :: s0 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:20 :: _machine
    override fun executeTransitionContent(source: APeerNamedAtRunTimeReachesTheRouterState, transitionIndex: Int) {
        when (source) {
            is APeerNamedAtRunTimeReachesTheRouterState.S0 -> transitionContentOfS0(transitionIndex)
            else -> {}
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
            1 -> transitionContentOfS0At1()
            else -> {}
        }
    }


    private fun transitionContentOfS0At0() {
                // SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:37 :: s0 :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("refused", "refused"), com.sce.runtime.ScriptSource.lua("_scxml_add(refused, 1)", "refused + 1"))) {
                return
            }
    }

    private fun transitionContentOfS0At1() {
                // SCE-MAP: a_peer_named_at_run_time_reaches_the_router.scxml:40 :: s0 :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("looped", "looped"), com.sce.runtime.ScriptSource.lua("_scxml_add(looped, 1)", "looped + 1"))) {
                return
            }
    }
}
