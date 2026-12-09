// SCE-GENERATED — DO NOT EDIT
// source-hash: 434f249c1bb070d8b92deb8043e81f67b1dd155410104620ab2e919672e2daf9
// source: test457.scxml

// GENERATED CODE — DO NOT EDIT
// Source: resources/457/test457.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: test457.scxml:5 :: _machine

package com.sce.generated.test457

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface Test457State : State {
    data object Fail : Test457State
    data object Pass : Test457State
    data object S0 : Test457State
    data object S1 : Test457State
    data object S2 : Test457State
    data object S3 : Test457State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface Test457Event : Event {
    data object Wildcard : Test457Event
    data object Bar : Test457Event
    sealed interface Error : Test457Event {
        data object Execution : Error
    }
    data object Foo : Test457Event
}
// --- State Machine (W3C SCXML) ---

class Test457StateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<Test457State, Test457Event>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `Var1` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `Var1` was assigned a value of another type, or the engine refused.
     */
    fun Var1(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "Var1")

    /**
     * §scxml-5.3: what the `Var4` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `Var4` was assigned a value of another type, or the engine refused.
     */
    fun Var4(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "Var4")

    /**
     * §scxml-5.3: what the `Var5` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `Var5` was assigned a value of another type, or the engine refused.
     *
     * The value as JSON text, serialised by the engine's own `JSON.stringify`
     * (§scxml-B-2) so the key order is the document's.
     */
    fun Var5(): String? =
        com.sce.runtime.DatamodelRead.readJson(scriptEngine, scriptSessionId, "Var5")

    override val initialState: Test457State = Test457State.S0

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
    override fun isFinalState(state: Test457State): Boolean = when (state) {
        is Test457State.Fail -> true
        is Test457State.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<Test457State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<Test457State, HistoryId>> =
            listOf(StateTarget(Test457State.S0))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s0's transition 0, as the microstep reads it.
        val transitionS0At0 = EnabledTransition<Test457State, HistoryId>(
            Test457State.S0,
            listOf(StateTarget(Test457State.S1)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s0's transition 1, as the microstep reads it.
        val transitionS0At1 = EnabledTransition<Test457State, HistoryId>(
            Test457State.S0,
            listOf(StateTarget(Test457State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 0, as the microstep reads it.
        val transitionS1At0 = EnabledTransition<Test457State, HistoryId>(
            Test457State.S1,
            listOf(StateTarget(Test457State.S2)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s1's transition 1, as the microstep reads it.
        val transitionS1At1 = EnabledTransition<Test457State, HistoryId>(
            Test457State.S1,
            listOf(StateTarget(Test457State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s2's transition 0, as the microstep reads it.
        val transitionS2At0 = EnabledTransition<Test457State, HistoryId>(
            Test457State.S2,
            listOf(StateTarget(Test457State.S3)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s2's transition 1, as the microstep reads it.
        val transitionS2At1 = EnabledTransition<Test457State, HistoryId>(
            Test457State.S2,
            listOf(StateTarget(Test457State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s3's transition 0, as the microstep reads it.
        val transitionS3At0 = EnabledTransition<Test457State, HistoryId>(
            Test457State.S3,
            listOf(StateTarget(Test457State.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s3's transition 1, as the microstep reads it.
        val transitionS3At1 = EnabledTransition<Test457State, HistoryId>(
            Test457State.S3,
            listOf(StateTarget(Test457State.Fail)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): Test457State? = when (stateId) {
        "fail" -> Test457State.Fail
        "pass" -> Test457State.Pass
        "s0" -> Test457State.S0
        "s1" -> Test457State.S1
        "s2" -> Test457State.S2
        "s3" -> Test457State.S3
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: Test457State): String = when (state) {
        is Test457State.Fail -> "fail"
        is Test457State.Pass -> "pass"
        is Test457State.S0 -> "s0"
        is Test457State.S1 -> "s1"
        is Test457State.S2 -> "s2"
        is Test457State.S3 -> "s3"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: Test457State): Int = when (state) {
        is Test457State.Fail -> 5
        is Test457State.Pass -> 4
        is Test457State.S0 -> 0
        is Test457State.S1 -> 1
        is Test457State.S2 -> 2
        is Test457State.S3 -> 3
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): Test457Event? = when (name) {
        "bar" -> Test457Event.Bar
        "error.execution" -> Test457Event.Error.Execution
        "foo" -> Test457Event.Foo
        "*" -> Test457Event.Wildcard
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: Test457Event): String? = when (event) {
        is Test457Event.Bar -> "bar"
        is Test457Event.Error.Execution -> "error.execution"
        is Test457Event.Foo -> "foo"
        is Test457Event.Wildcard -> "*"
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
            "test457",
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
        if (!declareHandedValue(engine, sid, "Var1", Test457Event.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'Var1' with expr
            try {
                engine.setVariable(sid, "Var1", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(Test457Event.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='Var1'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'Var2' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "Var2", Test457Event.Error.Execution)) {
            // W3C SCXML 5.2: Runtime variable 'Var2' (late binding, undefined)
            try {
                engine.evaluateExpr(sid, "undefined")
                engine.setVariable(sid, "Var2", null)
            } catch (_: Exception) {}
        }
        // §scxml-6.4: 'Var3' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "Var3", Test457Event.Error.Execution)) {
            // W3C SCXML 5.2: Runtime variable 'Var3' (late binding, undefined)
            try {
                engine.evaluateExpr(sid, "undefined")
                engine.setVariable(sid, "Var3", null)
            } catch (_: Exception) {}
        }
        // §scxml-6.4: 'Var4' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "Var4", Test457Event.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'Var4' with expr
            try {
                engine.setVariable(sid, "Var4", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("7", "7")))
            } catch (e: Exception) {
                raisePlatformError(Test457Event.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='Var4'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'Var5' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "Var5", Test457Event.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'Var5' with expr
            try {
                engine.setVariable(sid, "Var5", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("{1, 2, 3}", "[1,2,3]")))
            } catch (e: Exception) {
                raisePlatformError(Test457Event.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='Var5'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'Var6' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "Var6", Test457Event.Error.Execution)) {
            // W3C SCXML 5.2: Runtime variable 'Var6' (late binding, undefined)
            try {
                engine.evaluateExpr(sid, "undefined")
                engine.setVariable(sid, "Var6", null)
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
            raisePlatformError(Test457Event.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(Test457Event.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(Test457Event.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(Test457Event.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: Test457Event) {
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
    override fun bindCurrentEvent(event: Test457Event) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: Test457State, event: Test457Event?): EnabledTransition<Test457State, HistoryId>? = when (state) {
        is Test457State.S0 -> firstEnabledTransitionOfS0(state, event)
        is Test457State.S1 -> firstEnabledTransitionOfS1(state, event)
        is Test457State.S2 -> firstEnabledTransitionOfS2(state, event)
        is Test457State.S3 -> firstEnabledTransitionOfS3(state, event)
        else -> null
    }


    // s0's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS0(state: Test457State, event: Test457Event?): EnabledTransition<Test457State, HistoryId>? = when {
        event is Test457Event.Error.Execution -> TransitionsPart0.transitionS0At0
        event != null -> TransitionsPart0.transitionS0At1
        else -> null
    }


    // s1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS1(state: Test457State, event: Test457Event?): EnabledTransition<Test457State, HistoryId>? = when {
        event is Test457Event.Error.Execution -> TransitionsPart0.transitionS1At0
        event is Test457Event.Bar -> TransitionsPart0.transitionS1At1
        else -> null
    }


    // s2's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS2(state: Test457State, event: Test457Event?): EnabledTransition<Test457State, HistoryId>? = when {
        event == null && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("_scxml_eq(Var1, 0)", "Var1==0")) -> TransitionsPart0.transitionS2At0
        event == null -> TransitionsPart0.transitionS2At1
        else -> null
    }


    // s3's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS3(state: Test457State, event: Test457Event?): EnabledTransition<Test457State, HistoryId>? = when {
        event == null && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("_scxml_eq(Var6, 6)", "Var6==6")) -> TransitionsPart0.transitionS3At0
        event == null -> TransitionsPart0.transitionS3At1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: test457.scxml:5 :: _machine
    override fun onEntry(state: Test457State, isDefaultEntry: Boolean) {
        when (state) {
            is Test457State.Fail -> onEntryOfFail()
            is Test457State.Pass -> onEntryOfPass()
            is Test457State.S0 -> onEntryOfS0()
            is Test457State.S1 -> onEntryOfS1()
            is Test457State.S2 -> onEntryOfS2()
            is Test457State.S3 -> onEntryOfS3()
        }
    }


    private fun onEntryOfFail() {
                // SCE-MAP: test457.scxml:58 :: fail :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            // W3C SCXML 4.7: Log expression evaluation. An expression that fails
            // raises error.execution (W3C SCXML 5.9), and the error ends the
            // block (W3C SCXML 4.9).
            if (run log@{
                try {
                    println("Outcome: " + (scriptEngine?.evaluateExpr(scriptSessionId ?: "", com.sce.runtime.ScriptSource.lua("\"fail\"", "'fail'"))?.toString() ?: ""))
                    false
                } catch (_: Exception) {
                    raisePlatformError(Test457Event.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<log> expr failed to evaluate")
                    true
                }
            }) {
                return@run
            }
                }
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfPass() {
                // SCE-MAP: test457.scxml:57 :: pass :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            // W3C SCXML 4.7: Log expression evaluation. An expression that fails
            // raises error.execution (W3C SCXML 5.9), and the error ends the
            // block (W3C SCXML 4.9).
            if (run log@{
                try {
                    println("Outcome: " + (scriptEngine?.evaluateExpr(scriptSessionId ?: "", com.sce.runtime.ScriptSource.lua("\"pass\"", "'pass'"))?.toString() ?: ""))
                    false
                } catch (_: Exception) {
                    raisePlatformError(Test457Event.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<log> expr failed to evaluate")
                    true
                }
            }) {
                return@run
            }
                }
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS0() {
                // SCE-MAP: test457.scxml:15 :: s0 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run foreach@{
                assertScriptSession()
                val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                try {
                    engine.executeForeach(sid, com.sce.runtime.ScriptSource.lua("Var4", "Var4"), "Var2", "Var3") {


            engine.assign(sid, com.sce.runtime.ScriptSource.lua("Var1", "Var1"), com.sce.runtime.ScriptSource.lua("_scxml_add(Var1, 1)", "Var1 + 1"))
                    }
                    false
                } catch (e: com.sce.runtime.ActionBlockAbort) {
                    // W3C SCXML 4.9: a body element raised its error and ended the
                    // block; nothing more is raised here.
                    true
                } catch (e: Exception) {
                    raisePlatformError(Test457Event.Error.Execution, ErrorReason.FOREACH_INVALID, "<foreach array='Var4'> failed to iterate")
                    true
                }
            }) {
                // W3C SCXML 4.6 + 4.9: the block that contains the <foreach> ends.
                return@run
            } // end of run foreach@

            raiseInternal(Test457Event.Foo)
                }
    }

    private fun onEntryOfS1() {
                // SCE-MAP: test457.scxml:27 :: s1 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run foreach@{
                assertScriptSession()
                val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                try {
                    engine.executeForeach(sid, com.sce.runtime.ScriptSource.lua("Var5", "Var5"), "'continue'", "Var3") {


            engine.assign(sid, com.sce.runtime.ScriptSource.lua("Var1", "Var1"), com.sce.runtime.ScriptSource.lua("_scxml_add(Var1, 1)", "Var1 + 1"))
                    }
                    false
                } catch (e: com.sce.runtime.ActionBlockAbort) {
                    // W3C SCXML 4.9: a body element raised its error and ended the
                    // block; nothing more is raised here.
                    true
                } catch (e: Exception) {
                    raisePlatformError(Test457Event.Error.Execution, ErrorReason.FOREACH_INVALID, "<foreach array='Var5'> failed to iterate")
                    true
                }
            }) {
                // W3C SCXML 4.6 + 4.9: the block that contains the <foreach> ends.
                return@run
            } // end of run foreach@

            raiseInternal(Test457Event.Bar)
                }
    }

    private fun onEntryOfS2() {
                // SCE-MAP: test457.scxml:39 :: s2 :: _state_body
    }

    private fun onEntryOfS3() {
                // SCE-MAP: test457.scxml:47 :: s3 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("Var6", "Var6"), com.sce.runtime.ScriptSource.lua("0", "0"))) {
                return@run
            }


            if (run foreach@{
                assertScriptSession()
                val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                try {
                    engine.executeForeach(sid, com.sce.runtime.ScriptSource.lua("Var5", "Var5"), "Var2", "") {


            engine.assign(sid, com.sce.runtime.ScriptSource.lua("Var6", "Var6"), com.sce.runtime.ScriptSource.lua("_scxml_add(Var6, Var2)", "Var6 + Var2"))
                    }
                    false
                } catch (e: com.sce.runtime.ActionBlockAbort) {
                    // W3C SCXML 4.9: a body element raised its error and ended the
                    // block; nothing more is raised here.
                    true
                } catch (e: Exception) {
                    raisePlatformError(Test457Event.Error.Execution, ErrorReason.FOREACH_INVALID, "<foreach array='Var5'> failed to iterate")
                    true
                }
            }) {
                // W3C SCXML 4.6 + 4.9: the block that contains the <foreach> ends.
                return@run
            } // end of run foreach@
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: test457.scxml:5 :: _machine
    override fun onExit(state: Test457State) {
        when (state) {
            is Test457State.Fail -> onExitOfFail()
            is Test457State.Pass -> onExitOfPass()
            is Test457State.S0 -> onExitOfS0()
            is Test457State.S1 -> onExitOfS1()
            is Test457State.S2 -> onExitOfS2()
            is Test457State.S3 -> onExitOfS3()
        }
    }


    private fun onExitOfFail() {
                // SCE-MAP: test457.scxml:58 :: fail :: _state_body
    }

    private fun onExitOfPass() {
                // SCE-MAP: test457.scxml:57 :: pass :: _state_body
    }

    private fun onExitOfS0() {
                // SCE-MAP: test457.scxml:15 :: s0 :: _state_body
    }

    private fun onExitOfS1() {
                // SCE-MAP: test457.scxml:27 :: s1 :: _state_body
    }

    private fun onExitOfS2() {
                // SCE-MAP: test457.scxml:39 :: s2 :: _state_body
    }

    private fun onExitOfS3() {
                // SCE-MAP: test457.scxml:47 :: s3 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: test457.scxml:5 :: _machine
    override fun executeTransitionContent(source: Test457State, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
