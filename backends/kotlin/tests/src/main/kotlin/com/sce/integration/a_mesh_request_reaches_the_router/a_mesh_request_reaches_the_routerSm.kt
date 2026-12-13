// SCE-GENERATED — DO NOT EDIT
// source-hash: bae55c00c59af0099cacfb1e5bf15b491196bff2c0662186afef67106e400ec8
// source: a_mesh_request_reaches_the_router.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_mesh_request_reaches_the_router/a_mesh_request_reaches_the_router.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_mesh_request_reaches_the_router.scxml:30 :: _machine

package com.sce.integration.a_mesh_request_reaches_the_router

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface AMeshRequestReachesTheRouterState : State {
    data object Asking : AMeshRequestReachesTheRouterState
    data object Done : AMeshRequestReachesTheRouterState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface AMeshRequestReachesTheRouterEvent : Event {
    sealed interface Done : AMeshRequestReachesTheRouterEvent {
        sealed interface Invoke : Done {
            data object Self : Invoke
            data object Ask : Invoke
        }
    }
    sealed interface Error : AMeshRequestReachesTheRouterEvent {
        data object Execution : Error
        sealed interface Invoke : Error {
            data object Self : Invoke
            data object Ask : Invoke
        }
    }
}
// --- State Machine (W3C SCXML) ---

class AMeshRequestReachesTheRouterStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<AMeshRequestReachesTheRouterState, AMeshRequestReachesTheRouterEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `answered` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `answered` was assigned a value of another type, or the engine refused.
     */
    fun answered(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "answered")

    /**
     * §scxml-5.3: what the `failed` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `failed` was assigned a value of another type, or the engine refused.
     */
    fun failed(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "failed")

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

    override val initialState: AMeshRequestReachesTheRouterState = AMeshRequestReachesTheRouterState.Asking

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
    override fun isFinalState(state: AMeshRequestReachesTheRouterState): Boolean = when (state) {
        is AMeshRequestReachesTheRouterState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<AMeshRequestReachesTheRouterState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<AMeshRequestReachesTheRouterState, HistoryId>> =
            listOf(StateTarget(AMeshRequestReachesTheRouterState.Asking))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: asking's transition 0, as the microstep reads it.
        val transitionAskingAt0 = EnabledTransition<AMeshRequestReachesTheRouterState, HistoryId>(
            AMeshRequestReachesTheRouterState.Asking,
            listOf(StateTarget(AMeshRequestReachesTheRouterState.Done)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: asking's transition 1, as the microstep reads it.
        val transitionAskingAt1 = EnabledTransition<AMeshRequestReachesTheRouterState, HistoryId>(
            AMeshRequestReachesTheRouterState.Asking,
            listOf(StateTarget(AMeshRequestReachesTheRouterState.Done)),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: asking's transition 2, as the microstep reads it.
        val transitionAskingAt2 = EnabledTransition<AMeshRequestReachesTheRouterState, HistoryId>(
            AMeshRequestReachesTheRouterState.Asking,
            listOf(StateTarget(AMeshRequestReachesTheRouterState.Done)),
            2,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): AMeshRequestReachesTheRouterState? = when (stateId) {
        "asking" -> AMeshRequestReachesTheRouterState.Asking
        "done" -> AMeshRequestReachesTheRouterState.Done
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: AMeshRequestReachesTheRouterState): String = when (state) {
        is AMeshRequestReachesTheRouterState.Asking -> "asking"
        is AMeshRequestReachesTheRouterState.Done -> "done"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: AMeshRequestReachesTheRouterState): Int = when (state) {
        is AMeshRequestReachesTheRouterState.Asking -> 0
        is AMeshRequestReachesTheRouterState.Done -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): AMeshRequestReachesTheRouterEvent? = when (name) {
        "done.invoke" -> AMeshRequestReachesTheRouterEvent.Done.Invoke.Self
        "done.invoke.ask" -> AMeshRequestReachesTheRouterEvent.Done.Invoke.Ask
        "error.execution" -> AMeshRequestReachesTheRouterEvent.Error.Execution
        "error.invoke" -> AMeshRequestReachesTheRouterEvent.Error.Invoke.Self
        "error.invoke.ask" -> AMeshRequestReachesTheRouterEvent.Error.Invoke.Ask
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: AMeshRequestReachesTheRouterEvent): String? = when (event) {
        is AMeshRequestReachesTheRouterEvent.Done.Invoke.Self -> "done.invoke"
        is AMeshRequestReachesTheRouterEvent.Done.Invoke.Ask -> "done.invoke.ask"
        is AMeshRequestReachesTheRouterEvent.Error.Execution -> "error.execution"
        is AMeshRequestReachesTheRouterEvent.Error.Invoke.Self -> "error.invoke"
        is AMeshRequestReachesTheRouterEvent.Error.Invoke.Ask -> "error.invoke.ask"
    }


    // W3C SCXML 6.4: these invokes are run by the host, so their `done.invoke`
    // is accepted only through `completeHostInvoke`.
    override val hostInvokeIds: Set<String> = setOf(
        "ask",
    )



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
            "a_mesh_request_reaches_the_router",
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
        // §scxml-6.4: 'answered' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "answered", AMeshRequestReachesTheRouterEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'answered' with expr
            try {
                engine.setVariable(sid, "answered", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AMeshRequestReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='answered'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'failed' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "failed", AMeshRequestReachesTheRouterEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'failed' with expr
            try {
                engine.setVariable(sid, "failed", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AMeshRequestReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='failed'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'refused' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "refused", AMeshRequestReachesTheRouterEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'refused' with expr
            try {
                engine.setVariable(sid, "refused", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AMeshRequestReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='refused'> expr failed to evaluate")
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
            raisePlatformError(AMeshRequestReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(AMeshRequestReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(AMeshRequestReachesTheRouterEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(AMeshRequestReachesTheRouterEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: AMeshRequestReachesTheRouterEvent) {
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
    override fun bindCurrentEvent(event: AMeshRequestReachesTheRouterEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: AMeshRequestReachesTheRouterState, event: AMeshRequestReachesTheRouterEvent?): EnabledTransition<AMeshRequestReachesTheRouterState, HistoryId>? = when (state) {
        is AMeshRequestReachesTheRouterState.Asking -> firstEnabledTransitionOfAsking(state, event)
        else -> null
    }


    // asking's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfAsking(state: AMeshRequestReachesTheRouterState, event: AMeshRequestReachesTheRouterEvent?): EnabledTransition<AMeshRequestReachesTheRouterState, HistoryId>? = when {
        event is AMeshRequestReachesTheRouterEvent.Done.Invoke.Ask && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.invokeid == \"ask\")", "_event.invokeid === 'ask'")) -> TransitionsPart0.transitionAskingAt0
        event is AMeshRequestReachesTheRouterEvent.Error.Invoke.Ask && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("((_event.invokeid == \"ask\") and (_event.data == \"unreachable\"))", "_event.invokeid === 'ask' && _event.data === 'unreachable'")) -> TransitionsPart0.transitionAskingAt1
        event is AMeshRequestReachesTheRouterEvent.Error.Execution -> TransitionsPart0.transitionAskingAt2
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_mesh_request_reaches_the_router.scxml:30 :: _machine
    override fun onEntry(state: AMeshRequestReachesTheRouterState, isDefaultEntry: Boolean) {
        when (state) {
            is AMeshRequestReachesTheRouterState.Asking -> onEntryOfAsking()
            is AMeshRequestReachesTheRouterState.Done -> onEntryOfDone()
        }
    }


    private fun onEntryOfAsking() {
                // SCE-MAP: a_mesh_request_reaches_the_router.scxml:40 :: asking :: _state_body
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "asking.${System.identityHashCode(this)}.ask"
                    deferInvoke(AMeshRequestReachesTheRouterState.Asking, generatedInvokeId) {
                        // W3C SCXML 6.4.1: what the request says is evaluated
                        // now, when the invocation starts. An attribute that
                        // cannot be evaluated raises error.execution and starts
                        // nothing; a `<param>` that cannot is reported and
                        // dropped (W3C SCXML 5.7.1) while the invocation starts.
                        assertScriptSession()
                        val hostEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val hostSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        hostInvokeParams["_mesh_event"] =
                            (hostInvokeParams["_mesh_event"] ?: emptyList()) + "service.request.force"
                        hostInvokeParams["_mesh_deadline_ms"] =
                            (hostInvokeParams["_mesh_deadline_ms"] ?: emptyList()) + "250"
                        try {
                            // The param crosses as text, and `toString()` is the platform's
                            // spelling of the value; this is the document's.
                            val v = hostEngine.evaluateExpr(hostSid, com.sce.runtime.ScriptSource.lua("(1 + 2)", "1 + 2"))
                            hostInvokeParams["force"] =
                                (hostInvokeParams["force"] ?: emptyList()) + valueToWireString(v)
                            putParam(hostInvokePayload, "force", v)
                        } catch (_: Exception) {
                            // W3C SCXML 5.7.1: report the failure and omit the name and the
                            // value — the act still happens, without a field the document
                            // could not produce.
                            raisePlatformError(AMeshRequestReachesTheRouterEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> <param name='force'> expr failed to evaluate")
                        }
                        hostInvokeParams["speed"] =
                            (hostInvokeParams["speed"] ?: emptyList()) + "3"
                        putParam(hostInvokePayload, "speed", "3")
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "sce:mesh-rpc",
                                invokeId = "ask",
                                src = "#motor",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(AMeshRequestReachesTheRouterEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    private fun onEntryOfDone() {
                // SCE-MAP: a_mesh_request_reaches_the_router.scxml:61 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_mesh_request_reaches_the_router.scxml:30 :: _machine
    override fun onExit(state: AMeshRequestReachesTheRouterState) {
        when (state) {
            is AMeshRequestReachesTheRouterState.Asking -> onExitOfAsking()
            is AMeshRequestReachesTheRouterState.Done -> onExitOfDone()
        }
    }


    private fun onExitOfAsking() {
                // SCE-MAP: a_mesh_request_reaches_the_router.scxml:40 :: asking :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(AMeshRequestReachesTheRouterState.Asking)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("sce:mesh-rpc", "ask")
    }

    private fun onExitOfDone() {
                // SCE-MAP: a_mesh_request_reaches_the_router.scxml:61 :: done :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_mesh_request_reaches_the_router.scxml:30 :: _machine
    override fun executeTransitionContent(source: AMeshRequestReachesTheRouterState, transitionIndex: Int) {
        when (source) {
            is AMeshRequestReachesTheRouterState.Asking -> transitionContentOfAsking(transitionIndex)
            else -> {}
        }
    }


    // The content of `asking`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfAsking(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfAskingAt0()
            1 -> transitionContentOfAskingAt1()
            2 -> transitionContentOfAskingAt2()
            else -> {}
        }
    }


    private fun transitionContentOfAskingAt0() {
                // SCE-MAP: a_mesh_request_reaches_the_router.scxml:48 :: asking :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("answered", "answered"), com.sce.runtime.ScriptSource.lua("_scxml_add(answered, 1)", "answered + 1"))) {
                return
            }
    }

    private fun transitionContentOfAskingAt1() {
                // SCE-MAP: a_mesh_request_reaches_the_router.scxml:51 :: asking :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("failed", "failed"), com.sce.runtime.ScriptSource.lua("_scxml_add(failed, 1)", "failed + 1"))) {
                return
            }
    }

    private fun transitionContentOfAskingAt2() {
                // SCE-MAP: a_mesh_request_reaches_the_router.scxml:56 :: asking :: _transition_2


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("refused", "refused"), com.sce.runtime.ScriptSource.lua("_scxml_add(refused, 1)", "refused + 1"))) {
                return
            }
    }
}
