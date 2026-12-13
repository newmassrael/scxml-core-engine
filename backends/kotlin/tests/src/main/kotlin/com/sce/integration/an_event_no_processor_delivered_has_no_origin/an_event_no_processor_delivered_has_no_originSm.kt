// SCE-GENERATED — DO NOT EDIT
// source-hash: f576ad10a806b284571c9123127c92b949bc019c71120be9972de65e7a576d15
// source: an_event_no_processor_delivered_has_no_origin.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/an_event_no_processor_delivered_has_no_origin/an_event_no_processor_delivered_has_no_origin.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:27 :: _machine

package com.sce.integration.an_event_no_processor_delivered_has_no_origin

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface AnEventNoProcessorDeliveredHasNoOriginState : State {
    data object Asking : AnEventNoProcessorDeliveredHasNoOriginState
    data object Done : AnEventNoProcessorDeliveredHasNoOriginState
    data object Waiting : AnEventNoProcessorDeliveredHasNoOriginState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface AnEventNoProcessorDeliveredHasNoOriginEvent : Event {
    sealed interface Error : AnEventNoProcessorDeliveredHasNoOriginEvent {
        data object Execution : Error
    }
    sealed interface Host : AnEventNoProcessorDeliveredHasNoOriginEvent {
        data object Ask : Host
        data object Reply : Host
    }
    data object Posted : AnEventNoProcessorDeliveredHasNoOriginEvent
}
// --- State Machine (W3C SCXML) ---

class AnEventNoProcessorDeliveredHasNoOriginStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<AnEventNoProcessorDeliveredHasNoOriginState, AnEventNoProcessorDeliveredHasNoOriginEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `postedBlank` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `postedBlank` was assigned a value of another type, or the engine refused.
     */
    fun postedBlank(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "postedBlank")

    /**
     * §scxml-5.3: what the `replyBlank` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `replyBlank` was assigned a value of another type, or the engine refused.
     */
    fun replyBlank(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "replyBlank")

    override val initialState: AnEventNoProcessorDeliveredHasNoOriginState = AnEventNoProcessorDeliveredHasNoOriginState.Waiting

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
    override fun isFinalState(state: AnEventNoProcessorDeliveredHasNoOriginState): Boolean = when (state) {
        is AnEventNoProcessorDeliveredHasNoOriginState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<AnEventNoProcessorDeliveredHasNoOriginState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<AnEventNoProcessorDeliveredHasNoOriginState, HistoryId>> =
            listOf(StateTarget(AnEventNoProcessorDeliveredHasNoOriginState.Waiting))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: asking's transition 0, as the microstep reads it.
        val transitionAskingAt0 = EnabledTransition<AnEventNoProcessorDeliveredHasNoOriginState, HistoryId>(
            AnEventNoProcessorDeliveredHasNoOriginState.Asking,
            listOf(StateTarget(AnEventNoProcessorDeliveredHasNoOriginState.Done)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: waiting's transition 0, as the microstep reads it.
        val transitionWaitingAt0 = EnabledTransition<AnEventNoProcessorDeliveredHasNoOriginState, HistoryId>(
            AnEventNoProcessorDeliveredHasNoOriginState.Waiting,
            listOf(StateTarget(AnEventNoProcessorDeliveredHasNoOriginState.Asking)),
            0,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): AnEventNoProcessorDeliveredHasNoOriginState? = when (stateId) {
        "asking" -> AnEventNoProcessorDeliveredHasNoOriginState.Asking
        "done" -> AnEventNoProcessorDeliveredHasNoOriginState.Done
        "waiting" -> AnEventNoProcessorDeliveredHasNoOriginState.Waiting
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: AnEventNoProcessorDeliveredHasNoOriginState): String = when (state) {
        is AnEventNoProcessorDeliveredHasNoOriginState.Asking -> "asking"
        is AnEventNoProcessorDeliveredHasNoOriginState.Done -> "done"
        is AnEventNoProcessorDeliveredHasNoOriginState.Waiting -> "waiting"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: AnEventNoProcessorDeliveredHasNoOriginState): Int = when (state) {
        is AnEventNoProcessorDeliveredHasNoOriginState.Asking -> 1
        is AnEventNoProcessorDeliveredHasNoOriginState.Done -> 2
        is AnEventNoProcessorDeliveredHasNoOriginState.Waiting -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): AnEventNoProcessorDeliveredHasNoOriginEvent? = when (name) {
        "error.execution" -> AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution
        "host.ask" -> AnEventNoProcessorDeliveredHasNoOriginEvent.Host.Ask
        "host.reply" -> AnEventNoProcessorDeliveredHasNoOriginEvent.Host.Reply
        "posted" -> AnEventNoProcessorDeliveredHasNoOriginEvent.Posted
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: AnEventNoProcessorDeliveredHasNoOriginEvent): String? = when (event) {
        is AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution -> "error.execution"
        is AnEventNoProcessorDeliveredHasNoOriginEvent.Host.Ask -> "host.ask"
        is AnEventNoProcessorDeliveredHasNoOriginEvent.Host.Reply -> "host.reply"
        is AnEventNoProcessorDeliveredHasNoOriginEvent.Posted -> "posted"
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
            "an_event_no_processor_delivered_has_no_origin",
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
        // §scxml-6.4: 'postedBlank' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "postedBlank", AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'postedBlank' with expr
            try {
                engine.setVariable(sid, "postedBlank", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='postedBlank'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'replyBlank' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "replyBlank", AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'replyBlank' with expr
            try {
                engine.setVariable(sid, "replyBlank", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='replyBlank'> expr failed to evaluate")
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
            raisePlatformError(AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: AnEventNoProcessorDeliveredHasNoOriginEvent) {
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
    override fun bindCurrentEvent(event: AnEventNoProcessorDeliveredHasNoOriginEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: AnEventNoProcessorDeliveredHasNoOriginState, event: AnEventNoProcessorDeliveredHasNoOriginEvent?): EnabledTransition<AnEventNoProcessorDeliveredHasNoOriginState, HistoryId>? = when (state) {
        is AnEventNoProcessorDeliveredHasNoOriginState.Asking -> firstEnabledTransitionOfAsking(state, event)
        is AnEventNoProcessorDeliveredHasNoOriginState.Waiting -> firstEnabledTransitionOfWaiting(state, event)
        else -> null
    }


    // asking's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfAsking(state: AnEventNoProcessorDeliveredHasNoOriginState, event: AnEventNoProcessorDeliveredHasNoOriginEvent?): EnabledTransition<AnEventNoProcessorDeliveredHasNoOriginState, HistoryId>? = when {
        event is AnEventNoProcessorDeliveredHasNoOriginEvent.Host.Reply -> TransitionsPart0.transitionAskingAt0
        else -> null
    }


    // waiting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWaiting(state: AnEventNoProcessorDeliveredHasNoOriginState, event: AnEventNoProcessorDeliveredHasNoOriginEvent?): EnabledTransition<AnEventNoProcessorDeliveredHasNoOriginState, HistoryId>? = when {
        event is AnEventNoProcessorDeliveredHasNoOriginEvent.Posted -> TransitionsPart0.transitionWaitingAt0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:27 :: _machine
    override fun onEntry(state: AnEventNoProcessorDeliveredHasNoOriginState, isDefaultEntry: Boolean) {
        when (state) {
            is AnEventNoProcessorDeliveredHasNoOriginState.Asking -> onEntryOfAsking()
            is AnEventNoProcessorDeliveredHasNoOriginState.Done -> onEntryOfDone()
            is AnEventNoProcessorDeliveredHasNoOriginState.Waiting -> onEntryOfWaiting()
        }
    }


    private fun onEntryOfAsking() {
                // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:43 :: asking :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            // W3C SCXML 6.2.5: "x-sce-host" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "x-sce-host",
                eventName = "host.ask",
                target = "",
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
            if (hostServed == null && !hasEventProcessor("x-sce-host")) {
                raisePlatformError(AnEventNoProcessorDeliveredHasNoOriginEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='x-sce-host'> names a processor the host declared but never registered", "__send_0")
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfDone() {
                // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:54 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfWaiting() {
                // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:35 :: waiting :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:27 :: _machine
    override fun onExit(state: AnEventNoProcessorDeliveredHasNoOriginState) {
        when (state) {
            is AnEventNoProcessorDeliveredHasNoOriginState.Asking -> onExitOfAsking()
            is AnEventNoProcessorDeliveredHasNoOriginState.Done -> onExitOfDone()
            is AnEventNoProcessorDeliveredHasNoOriginState.Waiting -> onExitOfWaiting()
        }
    }


    private fun onExitOfAsking() {
                // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:43 :: asking :: _state_body
    }

    private fun onExitOfDone() {
                // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:54 :: done :: _state_body
    }

    private fun onExitOfWaiting() {
                // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:35 :: waiting :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:27 :: _machine
    override fun executeTransitionContent(source: AnEventNoProcessorDeliveredHasNoOriginState, transitionIndex: Int) {
        when (source) {
            is AnEventNoProcessorDeliveredHasNoOriginState.Asking -> transitionContentOfAsking(transitionIndex)
            is AnEventNoProcessorDeliveredHasNoOriginState.Waiting -> transitionContentOfWaiting(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfAskingAt0() {
                // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:47 :: asking :: _transition_0


            var ifCondFailed2 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("((_event.origin == nil) and (_event.origintype == nil))", "_event.origin === undefined && _event.origintype === undefined")) { ifCondFailed2 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("replyBlank", "replyBlank"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            }
            if (ifCondFailed2) {
                return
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
                // SCE-MAP: an_event_no_processor_delivered_has_no_origin.scxml:36 :: waiting :: _transition_0


            var ifCondFailed1 = false
            if (evaluateIfCond(com.sce.runtime.ScriptSource.lua("((_event.origin == nil) and (_event.origintype == nil))", "_event.origin === undefined && _event.origintype === undefined")) { ifCondFailed1 = true }) {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("postedBlank", "postedBlank"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
            }
            if (ifCondFailed1) {
                return
            }
    }
}
