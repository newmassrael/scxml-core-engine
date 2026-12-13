// SCE-GENERATED — DO NOT EDIT
// source-hash: 7998039ec52a7642f700c0295686317f66c38570370059241bbd8b2108f4d9d2
// source: a_delay_is_a_css2_time.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_delay_is_a_css2_time/a_delay_is_a_css2_time.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_delay_is_a_css2_time.scxml:26 :: _machine

package com.sce.integration.a_delay_is_a_css2_time

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface ADelayIsACss2TimeState : State {
    data object Done : ADelayIsACss2TimeState
    data object S0 : ADelayIsACss2TimeState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface ADelayIsACss2TimeEvent : Event {
    data object A : ADelayIsACss2TimeEvent
    data object B : ADelayIsACss2TimeEvent
    data object Bad : ADelayIsACss2TimeEvent
    sealed interface Error : ADelayIsACss2TimeEvent {
        data object Execution : Error
    }
}
// --- State Machine (W3C SCXML) ---

class ADelayIsACss2TimeStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<ADelayIsACss2TimeState, ADelayIsACss2TimeEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `errors` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `errors` was assigned a value of another type, or the engine refused.
     */
    fun errors(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "errors")

    /**
     * §scxml-5.3: what the `after` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `after` was assigned a value of another type, or the engine refused.
     */
    fun after(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "after")

    /**
     * §scxml-5.3: what the `bad` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `bad` was assigned a value of another type, or the engine refused.
     */
    fun bad(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "bad")

    /**
     * §scxml-5.3: what the `bSeen` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `bSeen` was assigned a value of another type, or the engine refused.
     */
    fun bSeen(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "bSeen")

    /**
     * §scxml-5.3: what the `aAfterB` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `aAfterB` was assigned a value of another type, or the engine refused.
     */
    fun aAfterB(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "aAfterB")

    /**
     * §scxml-5.3: what the `bare` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `bare` was assigned a value of another type, or the engine refused.
     */
    fun bare(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "bare")

    override val initialState: ADelayIsACss2TimeState = ADelayIsACss2TimeState.S0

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
    override fun isFinalState(state: ADelayIsACss2TimeState): Boolean = when (state) {
        is ADelayIsACss2TimeState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<ADelayIsACss2TimeState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<ADelayIsACss2TimeState, HistoryId>> =
            listOf(StateTarget(ADelayIsACss2TimeState.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<ADelayIsACss2TimeState, HistoryId>(
            ADelayIsACss2TimeState.S0,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<ADelayIsACss2TimeState, HistoryId>(
            ADelayIsACss2TimeState.S0,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 2, as the microstep reads it.
        val transitionS0At2 = EnabledTransition<ADelayIsACss2TimeState, HistoryId>(
            ADelayIsACss2TimeState.S0,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 3, as the microstep reads it.
        val transitionS0At3 = EnabledTransition<ADelayIsACss2TimeState, HistoryId>(
            ADelayIsACss2TimeState.S0,
            listOf(StateTarget(ADelayIsACss2TimeState.Done)),
            3,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): ADelayIsACss2TimeState? = when (stateId) {
        "done" -> ADelayIsACss2TimeState.Done
        "s0" -> ADelayIsACss2TimeState.S0
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: ADelayIsACss2TimeState): String = when (state) {
        is ADelayIsACss2TimeState.Done -> "done"
        is ADelayIsACss2TimeState.S0 -> "s0"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: ADelayIsACss2TimeState): Int = when (state) {
        is ADelayIsACss2TimeState.Done -> 1
        is ADelayIsACss2TimeState.S0 -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): ADelayIsACss2TimeEvent? = when (name) {
        "a" -> ADelayIsACss2TimeEvent.A
        "b" -> ADelayIsACss2TimeEvent.B
        "bad" -> ADelayIsACss2TimeEvent.Bad
        "error.execution" -> ADelayIsACss2TimeEvent.Error.Execution
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: ADelayIsACss2TimeEvent): String? = when (event) {
        is ADelayIsACss2TimeEvent.A -> "a"
        is ADelayIsACss2TimeEvent.B -> "b"
        is ADelayIsACss2TimeEvent.Bad -> "bad"
        is ADelayIsACss2TimeEvent.Error.Execution -> "error.execution"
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
            "a_delay_is_a_css2_time",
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
        // §scxml-6.4: 'errors' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "errors", ADelayIsACss2TimeEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'errors' with expr
            try {
                engine.setVariable(sid, "errors", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='errors'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'after' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "after", ADelayIsACss2TimeEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'after' with expr
            try {
                engine.setVariable(sid, "after", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='after'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'bad' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "bad", ADelayIsACss2TimeEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'bad' with expr
            try {
                engine.setVariable(sid, "bad", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='bad'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'bSeen' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "bSeen", ADelayIsACss2TimeEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'bSeen' with expr
            try {
                engine.setVariable(sid, "bSeen", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='bSeen'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'aAfterB' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "aAfterB", ADelayIsACss2TimeEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'aAfterB' with expr
            try {
                engine.setVariable(sid, "aAfterB", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("(-1)", "-1")))
            } catch (e: Exception) {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='aAfterB'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'bare' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "bare", ADelayIsACss2TimeEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'bare' with expr
            try {
                engine.setVariable(sid, "bare", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("5", "5")))
            } catch (e: Exception) {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='bare'> expr failed to evaluate")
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
            raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: ADelayIsACss2TimeEvent) {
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
    override fun bindCurrentEvent(event: ADelayIsACss2TimeEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: ADelayIsACss2TimeState, event: ADelayIsACss2TimeEvent?): EnabledTransition<ADelayIsACss2TimeState, HistoryId>? = when (state) {
        is ADelayIsACss2TimeState.S0 -> firstEnabledTransitionOfS0(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: ADelayIsACss2TimeState, event: ADelayIsACss2TimeEvent?): EnabledTransition<ADelayIsACss2TimeState, HistoryId>? = when {
        event is ADelayIsACss2TimeEvent.Error.Execution -> TransitionsPart0.transitionS0At0
        event is ADelayIsACss2TimeEvent.Bad -> TransitionsPart0.transitionS0At1
        event is ADelayIsACss2TimeEvent.B -> TransitionsPart0.transitionS0At2
        event is ADelayIsACss2TimeEvent.A -> TransitionsPart0.transitionS0At3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_delay_is_a_css2_time.scxml:26 :: _machine
    override fun onEntry(state: ADelayIsACss2TimeState, isDefaultEntry: Boolean) {
        when (state) {
            is ADelayIsACss2TimeState.Done -> onEntryOfDone()
            is ADelayIsACss2TimeState.S0 -> onEntryOfS0()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: a_delay_is_a_css2_time.scxml:67 :: done :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: a_delay_is_a_css2_time.scxml:39 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/3
                run {


            if (run send@{
            // W3C SCXML 6.2: the written delay is not a CSS2 time
            // (ARCHITECTURE.md, "Durations"; the build decided it once). It is
            // known before anything is evaluated, so the send ends here with
            // the argument error, as it does on every engine.
            raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.SEND_DELAY_INVALID, "<send> delay is not a CSS2 time", "__send_0")
            true
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
                // W3C SCXML 3.8: Onentry block 2/3
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // The expression failing is the argument error, and so is a value
            // that is not the CSS2 time the clause names (ARCHITECTURE.md,
            // "Durations"): the message is not scheduled under some default wait.
            val sendDelayText = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("bare", "bare")))
            } catch (_: Exception) {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> delayexpr could not be evaluated", "__send_1")
                return@send true
            }
            val sendDelayUs = com.sce.runtime.SendHelper.parseDelayUs(sendDelayText) ?: run {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.SEND_DELAY_INVALID, "<send> delayexpr is not a CSS2 time", "__send_1")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_1", sendDelayUs, ADelayIsACss2TimeEvent.Bad, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("after", "after"), com.sce.runtime.ScriptSource.lua("_scxml_add(after, 1)", "after + 1"))) {
                return@run
            }
                }
                // W3C SCXML 3.8: Onentry block 3/3
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // The expression failing is the argument error, and so is a value
            // that is not the CSS2 time the clause names (ARCHITECTURE.md,
            // "Durations"): the message is not scheduled under some default wait.
            val sendDelayText = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("\"0.57s\"", "'0.57s'")))
            } catch (_: Exception) {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> delayexpr could not be evaluated", "__send_2")
                return@send true
            }
            val sendDelayUs = com.sce.runtime.SendHelper.parseDelayUs(sendDelayText) ?: run {
                raisePlatformError(ADelayIsACss2TimeEvent.Error.Execution, ErrorReason.SEND_DELAY_INVALID, "<send> delayexpr is not a CSS2 time", "__send_2")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_2", sendDelayUs, ADelayIsACss2TimeEvent.A, EventMetadata.sentBy(sessionId, sendId = "__send_2", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_3", 569000L, ADelayIsACss2TimeEvent.B, EventMetadata.sentBy(sessionId, sendId = "__send_3", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: a_delay_is_a_css2_time.scxml:26 :: _machine
    override fun onExit(state: ADelayIsACss2TimeState) {
        when (state) {
            is ADelayIsACss2TimeState.Done -> onExitOfDone()
            is ADelayIsACss2TimeState.S0 -> onExitOfS0()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: a_delay_is_a_css2_time.scxml:67 :: done :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: a_delay_is_a_css2_time.scxml:39 :: s0 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_delay_is_a_css2_time.scxml:26 :: _machine
    override fun executeTransitionContent(source: ADelayIsACss2TimeState, transitionIndex: Int) {
        when (source) {
            is ADelayIsACss2TimeState.S0 -> transitionContentOfS0(transitionIndex)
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
            3 -> transitionContentOfS0At3()
            else -> {}
        }
    }


    private fun transitionContentOfS0At0() {
                // SCE-MAP: a_delay_is_a_css2_time.scxml:53 :: s0 :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("errors", "errors"), com.sce.runtime.ScriptSource.lua("_scxml_add(errors, 1)", "errors + 1"))) {
                return
            }
    }

    private fun transitionContentOfS0At1() {
                // SCE-MAP: a_delay_is_a_css2_time.scxml:56 :: s0 :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("bad", "bad"), com.sce.runtime.ScriptSource.lua("_scxml_add(bad, 1)", "bad + 1"))) {
                return
            }
    }

    private fun transitionContentOfS0At2() {
                // SCE-MAP: a_delay_is_a_css2_time.scxml:59 :: s0 :: _transition_2


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("bSeen", "bSeen"), com.sce.runtime.ScriptSource.lua("1", "1"))) {
                return
            }
    }

    private fun transitionContentOfS0At3() {
                // SCE-MAP: a_delay_is_a_css2_time.scxml:62 :: s0 :: _transition_3


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("aAfterB", "aAfterB"), com.sce.runtime.ScriptSource.lua("bSeen", "bSeen"))) {
                return
            }
    }
}
