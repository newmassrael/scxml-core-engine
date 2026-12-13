// SCE-GENERATED — DO NOT EDIT
// source-hash: 727dc4e641e5354370e1916310a7e6dd3837a7ec7fa73ba2f0888d444be5f4e4
// source: a_target_expression_is_routed_as_its_literal_is.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_target_expression_is_routed_as_its_literal_is/a_target_expression_is_routed_as_its_literal_is.scxml#kid
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:101 :: _machine

package com.sce.integration.a_target_expression_is_routed_as_its_literal_is

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState : State {
    data object Wait : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent : Event {
    sealed interface Error : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Hello : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent
    data object KAckLater : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent
    data object KAckNow : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent
    data object KLater : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent
    data object KNow : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent
    data object SAckLater : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent
    data object SAckNow : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent
    data object SLater : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent
    data object SNow : ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent
}
// --- State Machine (W3C SCXML) ---

class ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `tParent` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `tParent` was assigned a value of another type, or the engine refused.
     */
    fun tParent(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "tParent")

    override val initialState: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState = ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = true

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = true

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, HistoryId>> =
            listOf(StateTarget(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: wait's transition 0, as the microstep reads it.
        val transitionWaitAt0 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: wait's transition 1, as the microstep reads it.
        val transitionWaitAt1 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: wait's transition 2, as the microstep reads it.
        val transitionWaitAt2 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: wait's transition 3, as the microstep reads it.
        val transitionWaitAt3 = EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, HistoryId>(
            ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait,
            emptyList(),
            3,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState? = when (stateId) {
        "wait" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState): String = when (state) {
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait -> "wait"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState): Int = when (state) {
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent? = when (name) {
        "error.communication" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication
        "error.execution" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution
        "hello" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Hello
        "kAckLater" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KAckLater
        "kAckNow" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KAckNow
        "kLater" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KLater
        "kNow" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KNow
        "sAckLater" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SAckLater
        "sAckNow" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SAckNow
        "sLater" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SLater
        "sNow" -> ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SNow
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent): String? = when (event) {
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication -> "error.communication"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution -> "error.execution"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Hello -> "hello"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KAckLater -> "kAckLater"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KAckNow -> "kAckNow"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KLater -> "kLater"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KNow -> "kNow"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SAckLater -> "sAckLater"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SAckNow -> "sAckNow"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SLater -> "sLater"
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SNow -> "sNow"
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
            "a_target_expression_is_routed_as_its_literal_is__sce_synth_invoke__kid",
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
        // §scxml-6.4: 'tParent' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "tParent", ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'tParent' with expr
            try {
                engine.setVariable(sid, "tParent", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"#_parent\"", "'#_parent'")))
            } catch (e: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='tParent'> expr failed to evaluate")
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
            raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent) {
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
    override fun bindCurrentEvent(event: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, event: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent?): EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, HistoryId>? = when (state) {
        is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait -> firstEnabledTransitionOfWait(state, event)
    }


    // wait's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWait(state: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, event: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent?): EnabledTransition<ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, HistoryId>? = when {
        event is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KNow -> TransitionsPart0.transitionWaitAt0
        event is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KLater -> TransitionsPart0.transitionWaitAt1
        event is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SNow -> TransitionsPart0.transitionWaitAt2
        event is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SLater -> TransitionsPart0.transitionWaitAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:101 :: _machine
    override fun onEntry(state: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, isDefaultEntry: Boolean) {
        when (state) {
            is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait -> onEntryOfWait()
        }
    }


    private fun onEntryOfWait() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:106 :: wait :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_4")
                return@send true
            }
            toParent("hello", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:101 :: _machine
    override fun onExit(state: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState) {
        when (state) {
            is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait -> onExitOfWait()
        }
    }


    private fun onExitOfWait() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:106 :: wait :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:101 :: _machine
    override fun executeTransitionContent(source: ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState, transitionIndex: Int) {
        when (source) {
            is ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidState.Wait -> transitionContentOfWait(transitionIndex)
        }
    }


    // The content of `wait`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfWait(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfWaitAt0()
            1 -> transitionContentOfWaitAt1()
            2 -> transitionContentOfWaitAt2()
            3 -> transitionContentOfWaitAt3()
            else -> {}
        }
    }


    private fun transitionContentOfWaitAt0() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:110 :: wait :: _transition_0


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tParent", "tParent")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_0")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_0")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_0")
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
                eventName = "kAckNow",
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
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_0")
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
ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KAckNow,
"kAckNow",
                sendData,
0L,
                "__send_0",
                ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_0")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_0")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfWaitAt1() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:113 :: wait :: _transition_1


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tParent", "tParent")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_1")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_1")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_1")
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
                eventName = "kAckLater",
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
            // W3C SCXML 6.2.4: a `delay` is a property of the SEND, not of the
            // processor it named. The engine performs the act from its
            // scheduler drain at the deadline, including the W3C SCXML 6.2
            // report for an act nobody performed. W3C SCXML 6.3: it lands in
            // the delayed-send queue under the send id, so a `<cancel>`
            // reaches it and the host never sees the act.
            scheduleHostSend("__send_1", 10000L, hostRequest)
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
ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.KAckLater,
"kAckLater",
                sendData,
10000L,
                "__send_1",
                ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_1")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_1")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfWaitAt2() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:116 :: wait :: _transition_2


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tParent", "tParent")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_2")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_2")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_2")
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
                eventName = "sAckNow",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_2",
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
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_2")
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
ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SAckNow,
"sAckNow",
                sendData,
0L,
                "__send_2",
                ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_2")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_2")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfWaitAt3() {
                // SCE-MAP: a_target_expression_is_routed_as_its_literal_is.scxml:119 :: wait :: _transition_3


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("tParent", "tParent")))
            } catch (_: Exception) {
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_3")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_3")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_3")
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
                eventName = "sAckLater",
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_3",
                eventData = sendData,
                // SCE_MESH.md §mesh-10.7: the invokeid of the event being
                // processed now, carried back out as a W3C child's send to its
                // parent carries it (§scxml-6.4.1).
                invokeId = currentEventMetadata.invokeId
            )
            // W3C SCXML 6.2.4: a `delay` is a property of the SEND, not of the
            // processor it named. The engine performs the act from its
            // scheduler drain at the deadline, including the W3C SCXML 6.2
            // report for an act nobody performed. W3C SCXML 6.3: it lands in
            // the delayed-send queue under the send id, so a `<cancel>`
            // reaches it and the host never sees the act.
            scheduleHostSend("__send_3", 10000L, hostRequest)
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
ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.SAckLater,
"sAckLater",
                sendData,
10000L,
                "__send_3",
                ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_3")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(ATargetExpressionIsRoutedAsItsLiteralIsSceSynthInvokeKidEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_3")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            } // end of the Mesh-peer choice (SCE_MESH.md §mesh-19)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }
}
