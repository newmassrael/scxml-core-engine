// SCE-GENERATED — DO NOT EDIT
// source-hash: 0e632ea18e896bea24cf74313657aba02d906a276b3b64be501fc7738588903c
// source: event_type_names_its_queue.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/event_type_names_its_queue/event_type_names_its_queue.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: event_type_names_its_queue.scxml:29 :: _machine

package com.sce.integration.event_type_names_its_queue

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface EventTypeNamesItsQueueState : State {
    data object Done : EventTypeNamesItsQueueState
    data object S0 : EventTypeNamesItsQueueState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface EventTypeNamesItsQueueEvent : Event {
    sealed interface Error : EventTypeNamesItsQueueEvent {
        data object Execution : Error
    }
    data object Ext : EventTypeNamesItsQueueEvent
    data object Int : EventTypeNamesItsQueueEvent
    data object ViaInternalSend : EventTypeNamesItsQueueEvent
}
// --- State Machine (W3C SCXML) ---

class EventTypeNamesItsQueueStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<EventTypeNamesItsQueueState, EventTypeNamesItsQueueEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `intCode` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `intCode` was assigned a value of another type, or the engine refused.
     */
    fun intCode(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "intCode")

    /**
     * §scxml-5.3: what the `sendCode` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `sendCode` was assigned a value of another type, or the engine refused.
     */
    fun sendCode(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "sendCode")

    /**
     * §scxml-5.3: what the `extCode` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `extCode` was assigned a value of another type, or the engine refused.
     */
    fun extCode(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "extCode")

    override val initialState: EventTypeNamesItsQueueState = EventTypeNamesItsQueueState.S0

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
    override fun isFinalState(state: EventTypeNamesItsQueueState): Boolean = when (state) {
        is EventTypeNamesItsQueueState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<EventTypeNamesItsQueueState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<EventTypeNamesItsQueueState, HistoryId>> =
            listOf(StateTarget(EventTypeNamesItsQueueState.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<EventTypeNamesItsQueueState, HistoryId>(
            EventTypeNamesItsQueueState.S0,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<EventTypeNamesItsQueueState, HistoryId>(
            EventTypeNamesItsQueueState.S0,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 2, as the microstep reads it.
        val transitionS0At2 = EnabledTransition<EventTypeNamesItsQueueState, HistoryId>(
            EventTypeNamesItsQueueState.S0,
            listOf(StateTarget(EventTypeNamesItsQueueState.Done)),
            2,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): EventTypeNamesItsQueueState? = when (stateId) {
        "done" -> EventTypeNamesItsQueueState.Done
        "s0" -> EventTypeNamesItsQueueState.S0
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: EventTypeNamesItsQueueState): String = when (state) {
        is EventTypeNamesItsQueueState.Done -> "done"
        is EventTypeNamesItsQueueState.S0 -> "s0"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: EventTypeNamesItsQueueState): Int = when (state) {
        is EventTypeNamesItsQueueState.Done -> 1
        is EventTypeNamesItsQueueState.S0 -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): EventTypeNamesItsQueueEvent? = when (name) {
        "error.execution" -> EventTypeNamesItsQueueEvent.Error.Execution
        "ext" -> EventTypeNamesItsQueueEvent.Ext
        "int" -> EventTypeNamesItsQueueEvent.Int
        "viaInternalSend" -> EventTypeNamesItsQueueEvent.ViaInternalSend
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: EventTypeNamesItsQueueEvent): String? = when (event) {
        is EventTypeNamesItsQueueEvent.Error.Execution -> "error.execution"
        is EventTypeNamesItsQueueEvent.Ext -> "ext"
        is EventTypeNamesItsQueueEvent.Int -> "int"
        is EventTypeNamesItsQueueEvent.ViaInternalSend -> "viaInternalSend"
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
            "event_type_names_its_queue",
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
        // §scxml-6.4: 'intCode' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "intCode", EventTypeNamesItsQueueEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'intCode' with expr
            try {
                engine.setVariable(sid, "intCode", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(EventTypeNamesItsQueueEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='intCode'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'sendCode' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "sendCode", EventTypeNamesItsQueueEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'sendCode' with expr
            try {
                engine.setVariable(sid, "sendCode", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(EventTypeNamesItsQueueEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='sendCode'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'extCode' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "extCode", EventTypeNamesItsQueueEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'extCode' with expr
            try {
                engine.setVariable(sid, "extCode", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(EventTypeNamesItsQueueEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='extCode'> expr failed to evaluate")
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
            raisePlatformError(EventTypeNamesItsQueueEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(EventTypeNamesItsQueueEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(EventTypeNamesItsQueueEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(EventTypeNamesItsQueueEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: EventTypeNamesItsQueueEvent) {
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
    override fun bindCurrentEvent(event: EventTypeNamesItsQueueEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: EventTypeNamesItsQueueState, event: EventTypeNamesItsQueueEvent?): EnabledTransition<EventTypeNamesItsQueueState, HistoryId>? = when (state) {
        is EventTypeNamesItsQueueState.S0 -> firstEnabledTransitionOfS0(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: EventTypeNamesItsQueueState, event: EventTypeNamesItsQueueEvent?): EnabledTransition<EventTypeNamesItsQueueState, HistoryId>? = when {
        event is EventTypeNamesItsQueueEvent.Int -> TransitionsPart0.transitionS0At0
        event is EventTypeNamesItsQueueEvent.ViaInternalSend -> TransitionsPart0.transitionS0At1
        event is EventTypeNamesItsQueueEvent.Ext -> TransitionsPart0.transitionS0At2
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: event_type_names_its_queue.scxml:29 :: _machine
    override fun onEntry(state: EventTypeNamesItsQueueState, isDefaultEntry: Boolean) {
        when (state) {
            is EventTypeNamesItsQueueState.Done -> onEntryOfDone()
            is EventTypeNamesItsQueueState.S0 -> onEntryOfS0()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: event_type_names_its_queue.scxml:79 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: event_type_names_its_queue.scxml:39 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: send to this session's external queue
            send(EventTypeNamesItsQueueEvent.Ext, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)

            raiseInternal(EventTypeNamesItsQueueEvent.Int)


            if (run send@{
            var paramFailed = false
            assertScriptSession()
            val payloadEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val payloadSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            val sendPayload = mutableMapOf<String, Any?>()
            try {
                putParam(sendPayload, "a", payloadEngine.evaluateExpr(payloadSid, com.sce.runtime.ScriptSource.lua("1", "1")))
            } catch (_: Exception) {
                raisePlatformError(EventTypeNamesItsQueueEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<send> <param name='a'> could not be read")
                paramFailed = true
            }

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 5.10: an internal send carries `_event.data` just as an
            // external one does.
            raiseInternal(EventTypeNamesItsQueueEvent.ViaInternalSend, EventMetadata.internal(sendData))
            paramFailed
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: event_type_names_its_queue.scxml:29 :: _machine
    override fun onExit(state: EventTypeNamesItsQueueState) {
        when (state) {
            is EventTypeNamesItsQueueState.Done -> onExitOfDone()
            is EventTypeNamesItsQueueState.S0 -> onExitOfS0()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: event_type_names_its_queue.scxml:79 :: done :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: event_type_names_its_queue.scxml:39 :: s0 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: event_type_names_its_queue.scxml:29 :: _machine
    override fun executeTransitionContent(source: EventTypeNamesItsQueueState, transitionIndex: Int) {
        when (source) {
            is EventTypeNamesItsQueueState.S0 -> transitionContentOfS0(transitionIndex)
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
            2 -> transitionContentOfS0At2()
            else -> {}
        }
    }


    private fun transitionContentOfS0At0() {
                // SCE-MAP: event_type_names_its_queue.scxml:48 :: s0 :: _transition_0


            var ifCondFailed1 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("_scxml_eq(_event.type, \"internal\")", "_event.type == 'internal'")) { ifCondFailed1 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("intCode", "intCode"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            } else if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("_scxml_eq(_event.type, \"external\")", "_event.type == 'external'")) { ifCondFailed1 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("intCode", "intCode"), com.sce.runtime.ScriptSource.lua("2", "2"))) {
                return
            }
            } else {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("intCode", "intCode"), com.sce.runtime.ScriptSource.lua("3", "3"))) {
                return
            }
            }
            if (ifCondFailed1) {
                return
            }
    }

    private fun transitionContentOfS0At1() {
                // SCE-MAP: event_type_names_its_queue.scxml:58 :: s0 :: _transition_1


            var ifCondFailed2 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("_scxml_eq(_event.type, \"internal\")", "_event.type == 'internal'")) { ifCondFailed2 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("sendCode", "sendCode"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            } else if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("_scxml_eq(_event.type, \"external\")", "_event.type == 'external'")) { ifCondFailed2 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("sendCode", "sendCode"), com.sce.runtime.ScriptSource.lua("2", "2"))) {
                return
            }
            } else {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("sendCode", "sendCode"), com.sce.runtime.ScriptSource.lua("3", "3"))) {
                return
            }
            }
            if (ifCondFailed2) {
                return
            }
    }

    private fun transitionContentOfS0At2() {
                // SCE-MAP: event_type_names_its_queue.scxml:68 :: s0 :: _transition_2


            var ifCondFailed3 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("_scxml_eq(_event.type, \"internal\")", "_event.type == 'internal'")) { ifCondFailed3 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("extCode", "extCode"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            } else if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("_scxml_eq(_event.type, \"external\")", "_event.type == 'external'")) { ifCondFailed3 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("extCode", "extCode"), com.sce.runtime.ScriptSource.lua("2", "2"))) {
                return
            }
            } else {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("extCode", "extCode"), com.sce.runtime.ScriptSource.lua("3", "3"))) {
                return
            }
            }
            if (ifCondFailed3) {
                return
            }
    }
}
