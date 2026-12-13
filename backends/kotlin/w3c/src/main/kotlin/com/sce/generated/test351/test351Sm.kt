// SCE-GENERATED — DO NOT EDIT
// source-hash: 838cd6869def7576826fc8faf11220bbfd26d938c6a85600c25e891da983c5c7
// source: test351.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/351/test351.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test351.scxml:5 :: _machine

package com.sce.generated.test351

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test351State : State {
    data object Fail : Test351State
    data object Pass : Test351State
    data object S0 : Test351State
    data object S1 : Test351State
    data object S2 : Test351State
    data object S3 : Test351State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test351Event : Event {
    data object Wildcard : Test351Event
    sealed interface Error : Test351Event {
        data object Execution : Error
    }
    data object S0Event : Test351Event
    data object S0Event2 : Test351Event
    data object Timeout : Test351Event
}
// --- State Machine (W3C SCXML) ---

class Test351StateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<Test351State, Test351Event>(scriptEngine) {

    override val initialState: Test351State = Test351State.S0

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
    override fun isFinalState(state: Test351State): Boolean = when (state) {
        is Test351State.Fail -> true
        is Test351State.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test351State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test351State, HistoryId>> =
            listOf(StateTarget(Test351State.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<Test351State, HistoryId>(
            Test351State.S0,
            listOf(StateTarget(Test351State.S1)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<Test351State, HistoryId>(
            Test351State.S0,
            listOf(StateTarget(Test351State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 0, as the microstep reads it.
        val transitionS1At0 = EnabledTransition<Test351State, HistoryId>(
            Test351State.S1,
            listOf(StateTarget(Test351State.S2)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 1, as the microstep reads it.
        val transitionS1At1 = EnabledTransition<Test351State, HistoryId>(
            Test351State.S1,
            listOf(StateTarget(Test351State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s2's transition 0, as the microstep reads it.
        val transitionS2At0 = EnabledTransition<Test351State, HistoryId>(
            Test351State.S2,
            listOf(StateTarget(Test351State.S3)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: s2's transition 1, as the microstep reads it.
        val transitionS2At1 = EnabledTransition<Test351State, HistoryId>(
            Test351State.S2,
            listOf(StateTarget(Test351State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s3's transition 0, as the microstep reads it.
        val transitionS3At0 = EnabledTransition<Test351State, HistoryId>(
            Test351State.S3,
            listOf(StateTarget(Test351State.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s3's transition 1, as the microstep reads it.
        val transitionS3At1 = EnabledTransition<Test351State, HistoryId>(
            Test351State.S3,
            listOf(StateTarget(Test351State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test351State? = when (stateId) {
        "fail" -> Test351State.Fail
        "pass" -> Test351State.Pass
        "s0" -> Test351State.S0
        "s1" -> Test351State.S1
        "s2" -> Test351State.S2
        "s3" -> Test351State.S3
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test351State): String = when (state) {
        is Test351State.Fail -> "fail"
        is Test351State.Pass -> "pass"
        is Test351State.S0 -> "s0"
        is Test351State.S1 -> "s1"
        is Test351State.S2 -> "s2"
        is Test351State.S3 -> "s3"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test351State): Int = when (state) {
        is Test351State.Fail -> 5
        is Test351State.Pass -> 4
        is Test351State.S0 -> 0
        is Test351State.S1 -> 1
        is Test351State.S2 -> 2
        is Test351State.S3 -> 3
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test351Event? = when (name) {
        "error.execution" -> Test351Event.Error.Execution
        "s0Event" -> Test351Event.S0Event
        "s0Event2" -> Test351Event.S0Event2
        "timeout" -> Test351Event.Timeout
        "*" -> Test351Event.Wildcard
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test351Event): String? = when (event) {
        is Test351Event.Error.Execution -> "error.execution"
        is Test351Event.S0Event -> "s0Event"
        is Test351Event.S0Event2 -> "s0Event2"
        is Test351Event.Timeout -> "timeout"
        is Test351Event.Wildcard -> "*"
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
            "test351",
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
        // §scxml-6.4: 'Var1' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "Var1", Test351Event.Error.Execution)) {
            // W3C SCXML 5.2: Runtime variable 'Var1' (late binding, undefined)
            try {
                engine.evaluateExpr(sid, "undefined")
                engine.setVariable(sid, "Var1", null)
            } catch (_: Exception) {}
        }
        // §scxml-6.4: 'Var2' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "Var2", Test351Event.Error.Execution)) {
            // W3C SCXML 5.2: Runtime variable 'Var2' (late binding, undefined)
            try {
                engine.evaluateExpr(sid, "undefined")
                engine.setVariable(sid, "Var2", null)
            } catch (_: Exception) {}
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
            raisePlatformError(Test351Event.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(Test351Event.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(Test351Event.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(Test351Event.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: Test351Event) {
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
    override fun bindCurrentEvent(event: Test351Event) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test351State, event: Test351Event?): EnabledTransition<Test351State, HistoryId>? = when (state) {
        is Test351State.S0 -> firstEnabledTransitionOfS0(state, event)
        is Test351State.S1 -> firstEnabledTransitionOfS1(state, event)
        is Test351State.S2 -> firstEnabledTransitionOfS2(state, event)
        is Test351State.S3 -> firstEnabledTransitionOfS3(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: Test351State, event: Test351Event?): EnabledTransition<Test351State, HistoryId>? = when {
        event is Test351Event.S0Event -> TransitionsPart0.transitionS0At0
        event != null -> TransitionsPart0.transitionS0At1
        else -> null
    }


    // s1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS1(state: Test351State, event: Test351Event?): EnabledTransition<Test351State, HistoryId>? = when {
        event == null && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("_scxml_eq(Var1, \"send1\")", "Var1 == 'send1'")) -> TransitionsPart0.transitionS1At0
        event == null -> TransitionsPart0.transitionS1At1
        else -> null
    }


    // s2's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS2(state: Test351State, event: Test351Event?): EnabledTransition<Test351State, HistoryId>? = when {
        event is Test351Event.S0Event2 -> TransitionsPart0.transitionS2At0
        event != null -> TransitionsPart0.transitionS2At1
        else -> null
    }


    // s3's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS3(state: Test351State, event: Test351Event?): EnabledTransition<Test351State, HistoryId>? = when {
        event == null -> TransitionsPart0.transitionS3At0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test351.scxml:5 :: _machine
    override fun onEntry(state: Test351State, isDefaultEntry: Boolean) {
        when (state) {
            is Test351State.Fail -> onEntryOfFail()
            is Test351State.Pass -> onEntryOfPass()
            is Test351State.S0 -> onEntryOfS0()
            is Test351State.S1 -> onEntryOfS1()
            is Test351State.S2 -> onEntryOfS2()
            is Test351State.S3 -> onEntryOfS3()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: test351.scxml:50 :: fail :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: test351.scxml:49 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: test351.scxml:12 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", 5000000L, Test351Event.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: send to this session's external queue
            send(Test351Event.S0Event, EventMetadata.sentBy(sessionId, sendId = "send1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfS1() {
                // SCE-MAP: test351.scxml:26 :: s1 :: _state_body
    }

    private fun onEntryOfS2() {
                // SCE-MAP: test351.scxml:31 :: s2 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_1", 5000000L, Test351Event.Timeout, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.2: send to this session's external queue
            send(Test351Event.S0Event2, EventMetadata.sentBy(sessionId, sendId = "__send_2", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfS3() {
                // SCE-MAP: test351.scxml:43 :: s3 :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test351.scxml:5 :: _machine
    override fun onExit(state: Test351State) {
        when (state) {
            is Test351State.Fail -> onExitOfFail()
            is Test351State.Pass -> onExitOfPass()
            is Test351State.S0 -> onExitOfS0()
            is Test351State.S1 -> onExitOfS1()
            is Test351State.S2 -> onExitOfS2()
            is Test351State.S3 -> onExitOfS3()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: test351.scxml:50 :: fail :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: test351.scxml:49 :: pass :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: test351.scxml:12 :: s0 :: _state_body
    }

    private fun onExitOfS1() {
                // SCE-MAP: test351.scxml:26 :: s1 :: _state_body
    }

    private fun onExitOfS2() {
                // SCE-MAP: test351.scxml:31 :: s2 :: _state_body
    }

    private fun onExitOfS3() {
                // SCE-MAP: test351.scxml:43 :: s3 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test351.scxml:5 :: _machine
    override fun executeTransitionContent(source: Test351State, transitionIndex: Int) {
        when (source) {
            is Test351State.S0 -> transitionContentOfS0(transitionIndex)
            is Test351State.S2 -> transitionContentOfS2(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfS0At0() {
                // SCE-MAP: test351.scxml:18 :: s0 :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("Var1", "Var1"), com.sce.runtime.ScriptSource.lua("_event.sendid", "_event.sendid"))) {
                return
            }
    }

    // The content of `s2`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfS2(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfS2At0()
            else -> {}
        }
    }


    private fun transitionContentOfS2At0() {
                // SCE-MAP: test351.scxml:37 :: s2 :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("Var2", "Var2"), com.sce.runtime.ScriptSource.lua("_event.sendid", "_event.sendid"))) {
                return
            }
    }
}
