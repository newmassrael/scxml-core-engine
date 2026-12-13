// SCE-GENERATED — DO NOT EDIT
// source-hash: 9942fc4e34a40305c3dc7aaebdad83066ea1ffca7db233dd0f6e6621fea54f34
// source: single_region_deep_history.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/single_region_deep_history/single_region_deep_history.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: single_region_deep_history.scxml:24 :: _machine

package com.sce.integration.single_region_deep_history

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface SingleRegionDeepHistoryState : State {
    data object A : SingleRegionDeepHistoryState
    data object A1 : SingleRegionDeepHistoryState
    data object A2 : SingleRegionDeepHistoryState
    data object FailParent : SingleRegionDeepHistoryState
    data object FailRegion : SingleRegionDeepHistoryState
    data object P : SingleRegionDeepHistoryState
    data object Settled : SingleRegionDeepHistoryState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface SingleRegionDeepHistoryEvent : Event {
    data object Check : SingleRegionDeepHistoryEvent
    data object E : SingleRegionDeepHistoryEvent
    sealed interface Error : SingleRegionDeepHistoryEvent {
        data object Execution : Error
    }
}
// --- State Machine (W3C SCXML) ---

class SingleRegionDeepHistoryStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<SingleRegionDeepHistoryState, SingleRegionDeepHistoryEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `entered_p` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_p` was assigned a value of another type, or the engine refused.
     */
    fun enteredP(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_p")

    /**
     * §scxml-5.3: what the `entered_a` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_a` was assigned a value of another type, or the engine refused.
     */
    fun enteredA(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_a")

    /**
     * §scxml-5.3: what the `entered_a1` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered_a1` was assigned a value of another type, or the engine refused.
     */
    fun enteredA1(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered_a1")

    override val initialState: SingleRegionDeepHistoryState = SingleRegionDeepHistoryState.A1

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

    // W3C SCXML 3.3: State hierarchy parent mapping
    override fun parentOf(state: SingleRegionDeepHistoryState): SingleRegionDeepHistoryState? = when (state) {
        is SingleRegionDeepHistoryState.A -> SingleRegionDeepHistoryState.P
        is SingleRegionDeepHistoryState.A1 -> SingleRegionDeepHistoryState.A
        is SingleRegionDeepHistoryState.A2 -> SingleRegionDeepHistoryState.A
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: SingleRegionDeepHistoryState): Boolean = when (state) {
        is SingleRegionDeepHistoryState.A -> true
        else -> false
    }


    // W3C SCXML 3.4: Check if state is a parallel state
    override fun isParallelState(state: SingleRegionDeepHistoryState): Boolean = when (state) {
        is SingleRegionDeepHistoryState.P -> true
        else -> false
    }


    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: SingleRegionDeepHistoryState): Boolean = when (state) {
        is SingleRegionDeepHistoryState.FailParent -> true
        is SingleRegionDeepHistoryState.FailRegion -> true
        is SingleRegionDeepHistoryState.Settled -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: SingleRegionDeepHistoryState): List<SingleRegionDeepHistoryState> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: SingleRegionDeepHistoryState): List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>>
        get() = documentInitialTargetList

    // W3C SCXML 3.10: the state a <history> is declared in.
    override fun historyParentOf(history: HistoryId): SingleRegionDeepHistoryState = historyParents.getValue(history)

    // W3C SCXML 3.10.2: a <history>'s default transition target, as written.
    override fun historyDefaultTargetsOf(history: HistoryId): List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>> =
        historyDefaultTargets.getValue(history)

    // W3C SCXML 3.10: a state's <history> children, each with whether it is
    // deep — what the runtime records as the state is exited.
    override fun historiesOf(state: SingleRegionDeepHistoryState): List<Pair<HistoryId, Boolean>> =
        historiesByParent[state] ?: emptyList()

    private companion object {
        /** W3C SCXML 3.10: the `h` <history> (deep). */
        val historyH: HistoryId get() = HistoryId(0)

        val childStates: Map<SingleRegionDeepHistoryState, List<SingleRegionDeepHistoryState>> = LinkedHashMap<SingleRegionDeepHistoryState, List<SingleRegionDeepHistoryState>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<SingleRegionDeepHistoryState, List<SingleRegionDeepHistoryState>>) {
            table[SingleRegionDeepHistoryState.A] = listOf(SingleRegionDeepHistoryState.A1, SingleRegionDeepHistoryState.A2)
            table[SingleRegionDeepHistoryState.P] = listOf(SingleRegionDeepHistoryState.A)
        }


        val initialTargets: Map<SingleRegionDeepHistoryState, List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>>> = LinkedHashMap<SingleRegionDeepHistoryState, List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<SingleRegionDeepHistoryState, List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>>>) {
            table[SingleRegionDeepHistoryState.A] = listOf(StateTarget(SingleRegionDeepHistoryState.A1))
        }


        val documentInitialTargetList: List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>> =
            listOf(StateTarget(SingleRegionDeepHistoryState.P))

        val historyParents: Map<HistoryId, SingleRegionDeepHistoryState> = LinkedHashMap<HistoryId, SingleRegionDeepHistoryState>().also {
            historyParentsPart0(it)
        }

        private fun historyParentsPart0(table: MutableMap<HistoryId, SingleRegionDeepHistoryState>) {
            table[historyH] = SingleRegionDeepHistoryState.P
        }


        val historyDefaultTargets: Map<HistoryId, List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>>> = LinkedHashMap<HistoryId, List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>>>().also {
            historyDefaultTargetsPart0(it)
        }

        private fun historyDefaultTargetsPart0(table: MutableMap<HistoryId, List<EntryTarget<SingleRegionDeepHistoryState, HistoryId>>>) {
            table[historyH] = listOf(StateTarget(SingleRegionDeepHistoryState.A))
        }


        val historiesByParent: Map<SingleRegionDeepHistoryState, List<Pair<HistoryId, Boolean>>> = LinkedHashMap<SingleRegionDeepHistoryState, List<Pair<HistoryId, Boolean>>>().also {
            historiesByParentPart0(it)
        }

        private fun historiesByParentPart0(table: MutableMap<SingleRegionDeepHistoryState, List<Pair<HistoryId, Boolean>>>) {
            table[SingleRegionDeepHistoryState.P] = listOf(historyH to true)
        }

    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: a1's transition 0, as the microstep reads it.
        val transitionA1At0 = EnabledTransition<SingleRegionDeepHistoryState, HistoryId>(
            SingleRegionDeepHistoryState.A1,
            listOf(HistoryTarget(historyH)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: p's transition 0, as the microstep reads it.
        val transitionPAt0 = EnabledTransition<SingleRegionDeepHistoryState, HistoryId>(
            SingleRegionDeepHistoryState.P,
            listOf(StateTarget(SingleRegionDeepHistoryState.FailParent)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: p's transition 1, as the microstep reads it.
        val transitionPAt1 = EnabledTransition<SingleRegionDeepHistoryState, HistoryId>(
            SingleRegionDeepHistoryState.P,
            listOf(StateTarget(SingleRegionDeepHistoryState.FailRegion)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: p's transition 2, as the microstep reads it.
        val transitionPAt2 = EnabledTransition<SingleRegionDeepHistoryState, HistoryId>(
            SingleRegionDeepHistoryState.P,
            listOf(StateTarget(SingleRegionDeepHistoryState.FailRegion)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: p's transition 3, as the microstep reads it.
        val transitionPAt3 = EnabledTransition<SingleRegionDeepHistoryState, HistoryId>(
            SingleRegionDeepHistoryState.P,
            listOf(StateTarget(SingleRegionDeepHistoryState.Settled)),
            3,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): SingleRegionDeepHistoryState? = when (stateId) {
        "a" -> SingleRegionDeepHistoryState.A
        "a1" -> SingleRegionDeepHistoryState.A1
        "a2" -> SingleRegionDeepHistoryState.A2
        "failParent" -> SingleRegionDeepHistoryState.FailParent
        "failRegion" -> SingleRegionDeepHistoryState.FailRegion
        "p" -> SingleRegionDeepHistoryState.P
        "settled" -> SingleRegionDeepHistoryState.Settled
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: SingleRegionDeepHistoryState): String = when (state) {
        is SingleRegionDeepHistoryState.A -> "a"
        is SingleRegionDeepHistoryState.A1 -> "a1"
        is SingleRegionDeepHistoryState.A2 -> "a2"
        is SingleRegionDeepHistoryState.FailParent -> "failParent"
        is SingleRegionDeepHistoryState.FailRegion -> "failRegion"
        is SingleRegionDeepHistoryState.P -> "p"
        is SingleRegionDeepHistoryState.Settled -> "settled"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: SingleRegionDeepHistoryState): Int = when (state) {
        is SingleRegionDeepHistoryState.A -> 1
        is SingleRegionDeepHistoryState.A1 -> 2
        is SingleRegionDeepHistoryState.A2 -> 3
        is SingleRegionDeepHistoryState.FailParent -> 5
        is SingleRegionDeepHistoryState.FailRegion -> 6
        is SingleRegionDeepHistoryState.P -> 0
        is SingleRegionDeepHistoryState.Settled -> 4
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): SingleRegionDeepHistoryEvent? = when (name) {
        "check" -> SingleRegionDeepHistoryEvent.Check
        "e" -> SingleRegionDeepHistoryEvent.E
        "error.execution" -> SingleRegionDeepHistoryEvent.Error.Execution
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: SingleRegionDeepHistoryEvent): String? = when (event) {
        is SingleRegionDeepHistoryEvent.Check -> "check"
        is SingleRegionDeepHistoryEvent.E -> "e"
        is SingleRegionDeepHistoryEvent.Error.Execution -> "error.execution"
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
            "single_region_deep_history",
        )?.let { return it }

        // W3C SCXML 5.9.2: Register In() predicate callback, before any
        // `<data>` or top-level `<script>` can ask it
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        engine.setStateQueryCallback(sid) { stateId -> isStateActive(stateId) }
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
        // §scxml-6.4: 'entered_p' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_p", SingleRegionDeepHistoryEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_p' with expr
            try {
                engine.setVariable(sid, "entered_p", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(SingleRegionDeepHistoryEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_p'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_a' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_a", SingleRegionDeepHistoryEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_a' with expr
            try {
                engine.setVariable(sid, "entered_a", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(SingleRegionDeepHistoryEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_a'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered_a1' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered_a1", SingleRegionDeepHistoryEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered_a1' with expr
            try {
                engine.setVariable(sid, "entered_a1", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(SingleRegionDeepHistoryEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered_a1'> expr failed to evaluate")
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
            raisePlatformError(SingleRegionDeepHistoryEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(SingleRegionDeepHistoryEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(SingleRegionDeepHistoryEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(SingleRegionDeepHistoryEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: SingleRegionDeepHistoryEvent) {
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
    override fun bindCurrentEvent(event: SingleRegionDeepHistoryEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: SingleRegionDeepHistoryState, event: SingleRegionDeepHistoryEvent?): EnabledTransition<SingleRegionDeepHistoryState, HistoryId>? = when (state) {
        is SingleRegionDeepHistoryState.A1 -> firstEnabledTransitionOfA1(state, event)
        is SingleRegionDeepHistoryState.P -> firstEnabledTransitionOfP(state, event)
        else -> null
    }


    // a1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfA1(state: SingleRegionDeepHistoryState, event: SingleRegionDeepHistoryEvent?): EnabledTransition<SingleRegionDeepHistoryState, HistoryId>? = when {
        event is SingleRegionDeepHistoryEvent.E -> TransitionsPart0.transitionA1At0
        else -> null
    }


    // p's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfP(state: SingleRegionDeepHistoryState, event: SingleRegionDeepHistoryEvent?): EnabledTransition<SingleRegionDeepHistoryState, HistoryId>? = when {
        event is SingleRegionDeepHistoryEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_p, 2))", "entered_p != 2")) -> TransitionsPart0.transitionPAt0
        event is SingleRegionDeepHistoryEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_a, 2))", "entered_a != 2")) -> TransitionsPart0.transitionPAt1
        event is SingleRegionDeepHistoryEvent.Check && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(not _scxml_eq(entered_a1, 2))", "entered_a1 != 2")) -> TransitionsPart0.transitionPAt2
        event is SingleRegionDeepHistoryEvent.Check -> TransitionsPart0.transitionPAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: single_region_deep_history.scxml:24 :: _machine
    override fun onEntry(state: SingleRegionDeepHistoryState, isDefaultEntry: Boolean) {
        when (state) {
            is SingleRegionDeepHistoryState.A -> onEntryOfA()
            is SingleRegionDeepHistoryState.A1 -> onEntryOfA1()
            is SingleRegionDeepHistoryState.A2 -> onEntryOfA2()
            is SingleRegionDeepHistoryState.FailParent -> onEntryOfFailParent()
            is SingleRegionDeepHistoryState.FailRegion -> onEntryOfFailRegion()
            is SingleRegionDeepHistoryState.P -> onEntryOfP()
            is SingleRegionDeepHistoryState.Settled -> onEntryOfSettled()
        }
    }


    private fun onEntryOfA() {
                // SCE-MAP: single_region_deep_history.scxml:38 :: a :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_a", "entered_a"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_a, 1)", "entered_a + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfA1() {
                // SCE-MAP: single_region_deep_history.scxml:40 :: a1 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_a1", "entered_a1"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_a1, 1)", "entered_a1 + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfA2() {
                // SCE-MAP: single_region_deep_history.scxml:44 :: a2 :: _state_body
    }

    private fun onEntryOfFailParent() {
                // SCE-MAP: single_region_deep_history.scxml:53 :: failParent :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfFailRegion() {
                // SCE-MAP: single_region_deep_history.scxml:54 :: failRegion :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfP() {
                // SCE-MAP: single_region_deep_history.scxml:33 :: p :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered_p", "entered_p"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered_p, 1)", "entered_p + 1"))) {
                return@run
            }
                }
    }

    private fun onEntryOfSettled() {
                // SCE-MAP: single_region_deep_history.scxml:52 :: settled :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: single_region_deep_history.scxml:24 :: _machine
    override fun onExit(state: SingleRegionDeepHistoryState) {
        when (state) {
            is SingleRegionDeepHistoryState.A -> onExitOfA()
            is SingleRegionDeepHistoryState.A1 -> onExitOfA1()
            is SingleRegionDeepHistoryState.A2 -> onExitOfA2()
            is SingleRegionDeepHistoryState.FailParent -> onExitOfFailParent()
            is SingleRegionDeepHistoryState.FailRegion -> onExitOfFailRegion()
            is SingleRegionDeepHistoryState.P -> onExitOfP()
            is SingleRegionDeepHistoryState.Settled -> onExitOfSettled()
        }
    }


    private fun onExitOfA() {
                // SCE-MAP: single_region_deep_history.scxml:38 :: a :: _state_body
    }

    private fun onExitOfA1() {
                // SCE-MAP: single_region_deep_history.scxml:40 :: a1 :: _state_body
    }

    private fun onExitOfA2() {
                // SCE-MAP: single_region_deep_history.scxml:44 :: a2 :: _state_body
    }

    private fun onExitOfFailParent() {
                // SCE-MAP: single_region_deep_history.scxml:53 :: failParent :: _state_body
    }

    private fun onExitOfFailRegion() {
                // SCE-MAP: single_region_deep_history.scxml:54 :: failRegion :: _state_body
    }

    private fun onExitOfP() {
                // SCE-MAP: single_region_deep_history.scxml:33 :: p :: _state_body
    }

    private fun onExitOfSettled() {
                // SCE-MAP: single_region_deep_history.scxml:52 :: settled :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: single_region_deep_history.scxml:24 :: _machine
    override fun executeTransitionContent(source: SingleRegionDeepHistoryState, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
