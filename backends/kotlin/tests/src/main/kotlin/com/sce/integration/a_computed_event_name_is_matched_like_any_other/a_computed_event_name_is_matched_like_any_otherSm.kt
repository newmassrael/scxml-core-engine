// SCE-GENERATED — DO NOT EDIT
// source-hash: 28cabab9febf446d1abb3eb5ae325b382374a8683804404e452d87dfbbb0500b
// source: a_computed_event_name_is_matched_like_any_other.scxml

// GENERATED CODE — DO NOT EDIT
// Source: integration_resources/a_computed_event_name_is_matched_like_any_other/a_computed_event_name_is_matched_like_any_other.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:38 :: _machine

package com.sce.integration.a_computed_event_name_is_matched_like_any_other

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface AComputedEventNameIsMatchedLikeAnyOtherState : State {
    data object Pass : AComputedEventNameIsMatchedLikeAnyOtherState
    data object S1 : AComputedEventNameIsMatchedLikeAnyOtherState
    data object S2 : AComputedEventNameIsMatchedLikeAnyOtherState
    data object S3 : AComputedEventNameIsMatchedLikeAnyOtherState
    data object S4 : AComputedEventNameIsMatchedLikeAnyOtherState
    data object S5 : AComputedEventNameIsMatchedLikeAnyOtherState
    data object S6 : AComputedEventNameIsMatchedLikeAnyOtherState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface AComputedEventNameIsMatchedLikeAnyOtherEvent : Event {
    data object Wildcard : AComputedEventNameIsMatchedLikeAnyOtherEvent
    sealed interface Error : AComputedEventNameIsMatchedLikeAnyOtherEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Request : AComputedEventNameIsMatchedLikeAnyOtherEvent
}
// --- Transition table (§synth-6.2.6), because the document declares it ---

/**
 * One transition of this machine, as constant data. Nothing in the machine
 * reads it: a host that draws the machine, or checks it against its own
 * design, does. `from`, `to` and `event` are this file's own
 * [AComputedEventNameIsMatchedLikeAnyOtherState] and [AComputedEventNameIsMatchedLikeAnyOtherEvent]; `index` is the
 * transition's position within its state in document order; `annotation` is
 * the `sce:req` tokens as written, space-separated and uninterpreted. `to` and
 * `event` are null where a transition has no single id in those hierarchies: a
 * targetless transition, a first target that is a `<history>`, an eventless
 * transition, a wildcard or prefix descriptor, or several descriptors.
 * `targets` and `events` are the complete answer there: the whole target set
 * and every descriptor as written, space-separated (`*`, a prefix such as
 * `error.*` and a literal name alike, none resolved), empty when the
 * transition has none. `sce-codegen transition-table` lists the same
 * transitions in the same order.
 */
data class AComputedEventNameIsMatchedLikeAnyOtherTransition(
    val from: AComputedEventNameIsMatchedLikeAnyOtherState,
    val to: AComputedEventNameIsMatchedLikeAnyOtherState?,
    val event: AComputedEventNameIsMatchedLikeAnyOtherEvent?,
    val targets: String,
    val events: String,
    val index: Int,
    val annotation: String,
)

object AComputedEventNameIsMatchedLikeAnyOtherTransitions {
    /** The digest of the source set this machine was generated from: the `source-hash` of the file's own header, as a value. */
    const val SOURCE_HASH: String = "28cabab9febf446d1abb3eb5ae325b382374a8683804404e452d87dfbbb0500b"

    /** Every transition of the machine. */
    val all: List<AComputedEventNameIsMatchedLikeAnyOtherTransition> = listOf(
        AComputedEventNameIsMatchedLikeAnyOtherTransition(AComputedEventNameIsMatchedLikeAnyOtherState.S1, AComputedEventNameIsMatchedLikeAnyOtherState.S2, AComputedEventNameIsMatchedLikeAnyOtherEvent.Request, "s2", "request", 0, ""),
        AComputedEventNameIsMatchedLikeAnyOtherTransition(AComputedEventNameIsMatchedLikeAnyOtherState.S2, AComputedEventNameIsMatchedLikeAnyOtherState.S3, null, "s3", "*", 0, ""),
        AComputedEventNameIsMatchedLikeAnyOtherTransition(AComputedEventNameIsMatchedLikeAnyOtherState.S3, AComputedEventNameIsMatchedLikeAnyOtherState.S4, AComputedEventNameIsMatchedLikeAnyOtherEvent.Request, "s4", "request", 0, ""),
        AComputedEventNameIsMatchedLikeAnyOtherTransition(AComputedEventNameIsMatchedLikeAnyOtherState.S4, AComputedEventNameIsMatchedLikeAnyOtherState.S5, null, "s5", "*", 0, ""),
        AComputedEventNameIsMatchedLikeAnyOtherTransition(AComputedEventNameIsMatchedLikeAnyOtherState.S5, AComputedEventNameIsMatchedLikeAnyOtherState.S6, AComputedEventNameIsMatchedLikeAnyOtherEvent.Request, "s6", "request", 0, ""),
        AComputedEventNameIsMatchedLikeAnyOtherTransition(AComputedEventNameIsMatchedLikeAnyOtherState.S6, AComputedEventNameIsMatchedLikeAnyOtherState.Pass, null, "pass", "*", 0, ""),
    )
}

// --- State Machine (W3C SCXML) ---

class AComputedEventNameIsMatchedLikeAnyOtherStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<AComputedEventNameIsMatchedLikeAnyOtherState, AComputedEventNameIsMatchedLikeAnyOtherEvent>(scriptEngine) {

    override val initialState: AComputedEventNameIsMatchedLikeAnyOtherState = AComputedEventNameIsMatchedLikeAnyOtherState.S1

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
    override fun isFinalState(state: AComputedEventNameIsMatchedLikeAnyOtherState): Boolean = when (state) {
        is AComputedEventNameIsMatchedLikeAnyOtherState.Pass -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>> =
            listOf(StateTarget(AComputedEventNameIsMatchedLikeAnyOtherState.S1))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: s1's transition 0, as the microstep reads it.
        val transitionS1At0 = EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>(
            AComputedEventNameIsMatchedLikeAnyOtherState.S1,
            listOf(StateTarget(AComputedEventNameIsMatchedLikeAnyOtherState.S2)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s2's transition 0, as the microstep reads it.
        val transitionS2At0 = EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>(
            AComputedEventNameIsMatchedLikeAnyOtherState.S2,
            listOf(StateTarget(AComputedEventNameIsMatchedLikeAnyOtherState.S3)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s3's transition 0, as the microstep reads it.
        val transitionS3At0 = EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>(
            AComputedEventNameIsMatchedLikeAnyOtherState.S3,
            listOf(StateTarget(AComputedEventNameIsMatchedLikeAnyOtherState.S4)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s4's transition 0, as the microstep reads it.
        val transitionS4At0 = EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>(
            AComputedEventNameIsMatchedLikeAnyOtherState.S4,
            listOf(StateTarget(AComputedEventNameIsMatchedLikeAnyOtherState.S5)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s5's transition 0, as the microstep reads it.
        val transitionS5At0 = EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>(
            AComputedEventNameIsMatchedLikeAnyOtherState.S5,
            listOf(StateTarget(AComputedEventNameIsMatchedLikeAnyOtherState.S6)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: s6's transition 0, as the microstep reads it.
        val transitionS6At0 = EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>(
            AComputedEventNameIsMatchedLikeAnyOtherState.S6,
            listOf(StateTarget(AComputedEventNameIsMatchedLikeAnyOtherState.Pass)),
            0,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): AComputedEventNameIsMatchedLikeAnyOtherState? = when (stateId) {
        "pass" -> AComputedEventNameIsMatchedLikeAnyOtherState.Pass
        "s1" -> AComputedEventNameIsMatchedLikeAnyOtherState.S1
        "s2" -> AComputedEventNameIsMatchedLikeAnyOtherState.S2
        "s3" -> AComputedEventNameIsMatchedLikeAnyOtherState.S3
        "s4" -> AComputedEventNameIsMatchedLikeAnyOtherState.S4
        "s5" -> AComputedEventNameIsMatchedLikeAnyOtherState.S5
        "s6" -> AComputedEventNameIsMatchedLikeAnyOtherState.S6
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: AComputedEventNameIsMatchedLikeAnyOtherState): String = when (state) {
        is AComputedEventNameIsMatchedLikeAnyOtherState.Pass -> "pass"
        is AComputedEventNameIsMatchedLikeAnyOtherState.S1 -> "s1"
        is AComputedEventNameIsMatchedLikeAnyOtherState.S2 -> "s2"
        is AComputedEventNameIsMatchedLikeAnyOtherState.S3 -> "s3"
        is AComputedEventNameIsMatchedLikeAnyOtherState.S4 -> "s4"
        is AComputedEventNameIsMatchedLikeAnyOtherState.S5 -> "s5"
        is AComputedEventNameIsMatchedLikeAnyOtherState.S6 -> "s6"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: AComputedEventNameIsMatchedLikeAnyOtherState): Int = when (state) {
        is AComputedEventNameIsMatchedLikeAnyOtherState.Pass -> 6
        is AComputedEventNameIsMatchedLikeAnyOtherState.S1 -> 0
        is AComputedEventNameIsMatchedLikeAnyOtherState.S2 -> 1
        is AComputedEventNameIsMatchedLikeAnyOtherState.S3 -> 2
        is AComputedEventNameIsMatchedLikeAnyOtherState.S4 -> 3
        is AComputedEventNameIsMatchedLikeAnyOtherState.S5 -> 4
        is AComputedEventNameIsMatchedLikeAnyOtherState.S6 -> 5
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): AComputedEventNameIsMatchedLikeAnyOtherEvent? = when (name) {
        "error.communication" -> AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Communication
        "error.execution" -> AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution
        "request" -> AComputedEventNameIsMatchedLikeAnyOtherEvent.Request
        "*" -> AComputedEventNameIsMatchedLikeAnyOtherEvent.Wildcard
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: AComputedEventNameIsMatchedLikeAnyOtherEvent): String? = when (event) {
        is AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Communication -> "error.communication"
        is AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution -> "error.execution"
        is AComputedEventNameIsMatchedLikeAnyOtherEvent.Request -> "request"
        is AComputedEventNameIsMatchedLikeAnyOtherEvent.Wildcard -> "*"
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
            "a_computed_event_name_is_matched_like_any_other",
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
            raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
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
            raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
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
            raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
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
            raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: AComputedEventNameIsMatchedLikeAnyOtherEvent) {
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
    override fun bindCurrentEvent(event: AComputedEventNameIsMatchedLikeAnyOtherEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: AComputedEventNameIsMatchedLikeAnyOtherState, event: AComputedEventNameIsMatchedLikeAnyOtherEvent?): EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>? = when (state) {
        is AComputedEventNameIsMatchedLikeAnyOtherState.S1 -> firstEnabledTransitionOfS1(state, event)
        is AComputedEventNameIsMatchedLikeAnyOtherState.S2 -> firstEnabledTransitionOfS2(state, event)
        is AComputedEventNameIsMatchedLikeAnyOtherState.S3 -> firstEnabledTransitionOfS3(state, event)
        is AComputedEventNameIsMatchedLikeAnyOtherState.S4 -> firstEnabledTransitionOfS4(state, event)
        is AComputedEventNameIsMatchedLikeAnyOtherState.S5 -> firstEnabledTransitionOfS5(state, event)
        is AComputedEventNameIsMatchedLikeAnyOtherState.S6 -> firstEnabledTransitionOfS6(state, event)
        else -> null
    }


    // s1's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS1(state: AComputedEventNameIsMatchedLikeAnyOtherState, event: AComputedEventNameIsMatchedLikeAnyOtherEvent?): EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>? = when {
        event is AComputedEventNameIsMatchedLikeAnyOtherEvent.Request && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.name == \"request.new\")", "_event.name === 'request.new'")) -> TransitionsPart0.transitionS1At0
        else -> null
    }


    // s2's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS2(state: AComputedEventNameIsMatchedLikeAnyOtherState, event: AComputedEventNameIsMatchedLikeAnyOtherEvent?): EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>? = when {
        event != null && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.name == \"other.thing\")", "_event.name === 'other.thing'")) -> TransitionsPart0.transitionS2At0
        else -> null
    }


    // s3's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS3(state: AComputedEventNameIsMatchedLikeAnyOtherState, event: AComputedEventNameIsMatchedLikeAnyOtherEvent?): EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>? = when {
        event is AComputedEventNameIsMatchedLikeAnyOtherEvent.Request && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.name == \"request.again\")", "_event.name === 'request.again'")) -> TransitionsPart0.transitionS3At0
        else -> null
    }


    // s4's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS4(state: AComputedEventNameIsMatchedLikeAnyOtherState, event: AComputedEventNameIsMatchedLikeAnyOtherEvent?): EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>? = when {
        event != null && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.name == \"last.one\")", "_event.name === 'last.one'")) -> TransitionsPart0.transitionS4At0
        else -> null
    }


    // s5's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS5(state: AComputedEventNameIsMatchedLikeAnyOtherState, event: AComputedEventNameIsMatchedLikeAnyOtherEvent?): EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>? = when {
        event is AComputedEventNameIsMatchedLikeAnyOtherEvent.Request && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.name == \"request.third\")", "_event.name === 'request.third'")) -> TransitionsPart0.transitionS5At0
        else -> null
    }


    // s6's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfS6(state: AComputedEventNameIsMatchedLikeAnyOtherState, event: AComputedEventNameIsMatchedLikeAnyOtherEvent?): EnabledTransition<AComputedEventNameIsMatchedLikeAnyOtherState, HistoryId>? = when {
        event != null && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.name == \"last.two\")", "_event.name === 'last.two'")) -> TransitionsPart0.transitionS6At0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:38 :: _machine
    override fun onEntry(state: AComputedEventNameIsMatchedLikeAnyOtherState, isDefaultEntry: Boolean) {
        when (state) {
            is AComputedEventNameIsMatchedLikeAnyOtherState.Pass -> onEntryOfPass()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S1 -> onEntryOfS1()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S2 -> onEntryOfS2()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S3 -> onEntryOfS3()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S4 -> onEntryOfS4()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S5 -> onEntryOfS5()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S6 -> onEntryOfS6()
        }
    }


    private fun onEntryOfPass() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:78 :: pass :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfS1() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:42 :: s1 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // An event name that evaluates to nothing names no event: the same
            // failure as one that does not evaluate (test172).
            val sendEventName = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("(\"request.\" .. \"new\")", "'request.' + 'new'")))
            } catch (_: Exception) {
                ""
            }
            if (sendEventName.isEmpty()) {
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> eventexpr could not be evaluated to an event name", "__send_0")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 3.12.1 + 5.10: a computed name is delivered as the event
            // the document's names resolve it to (its own, the longest token
            // prefix of it the document writes, or its wildcard), and `_event.name`
            // is the whole name when the member is not called that.
            val sendEvent = resolveArrivingEvent(sendEventName)
            // W3C SCXML 6.2: send to this session's external queue
            if (sendEvent != null) send(sendEvent, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData).copy(name = arrivalNameOf(sendEvent, sendEventName)))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfS2() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:48 :: s2 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // An event name that evaluates to nothing names no event: the same
            // failure as one that does not evaluate (test172).
            val sendEventName = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("(\"other.\" .. \"thing\")", "'other.' + 'thing'")))
            } catch (_: Exception) {
                ""
            }
            if (sendEventName.isEmpty()) {
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> eventexpr could not be evaluated to an event name", "__send_1")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 3.12.1 + 5.10: a computed name is delivered as the event
            // the document's names resolve it to (its own, the longest token
            // prefix of it the document writes, or its wildcard), and `_event.name`
            // is the whole name when the member is not called that.
            val sendEvent = resolveArrivingEvent(sendEventName)
            // W3C SCXML 6.2: Delayed send
            if (sendEvent != null) scheduleSend("__send_1", 20000L, sendEvent, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData).copy(name = arrivalNameOf(sendEvent, sendEventName)))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfS3() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:54 :: s3 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // An event name that evaluates to nothing names no event: the same
            // failure as one that does not evaluate (test172).
            val sendEventName = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("(\"request.\" .. \"again\")", "'request.' + 'again'")))
            } catch (_: Exception) {
                ""
            }
            if (sendEventName.isEmpty()) {
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> eventexpr could not be evaluated to an event name", "__send_2")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 3.12.1 + 5.10: a computed name is delivered as the event
            // the document's names resolve it to (its own, the longest token
            // prefix of it the document writes, or its wildcard), and `_event.name`
            // is the whole name when the member is not called that.
            val sendEvent = resolveArrivingEvent(sendEventName)
            // W3C SCXML 5.10: an internal send carries `_event.data` just as an
            // external one does.
            if (sendEvent != null) raiseInternal(sendEvent, EventMetadata.internal(sendData).copy(name = arrivalNameOf(sendEvent, sendEventName)))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfS4() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:60 :: s4 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // An event name that evaluates to nothing names no event: the same
            // failure as one that does not evaluate (test172).
            val sendEventName = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("(\"last.\" .. \"one\")", "'last.' + 'one'")))
            } catch (_: Exception) {
                ""
            }
            if (sendEventName.isEmpty()) {
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> eventexpr could not be evaluated to an event name", "__send_3")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 3.12.1 + 5.10: a computed name is delivered as the event
            // the document's names resolve it to (its own, the longest token
            // prefix of it the document writes, or its wildcard), and `_event.name`
            // is the whole name when the member is not called that.
            val sendEvent = resolveArrivingEvent(sendEventName)
            // W3C SCXML 5.10: an internal send carries `_event.data` just as an
            // external one does.
            // W3C SCXML 6.2.4: a delay postpones the send, it does not change
            // where it goes — the event joins the internal queue when due.
            if (sendEvent != null) scheduleInternalSend("__send_3", 20000L, sendEvent, EventMetadata.internal(sendData).copy(name = arrivalNameOf(sendEvent, sendEventName)))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfS5() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:66 :: s5 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // An event name that evaluates to nothing names no event: the same
            // failure as one that does not evaluate (test172).
            val sendEventName = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("(\"request.\" .. \"third\")", "'request.' + 'third'")))
            } catch (_: Exception) {
                ""
            }
            if (sendEventName.isEmpty()) {
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> eventexpr could not be evaluated to an event name", "__send_4")
                return@send true
            }
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("\"#_internal\"", "'#_internal'")))
            } catch (_: Exception) {
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_4")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_4")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_4")
                return@send true
            }
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            // W3C SCXML 3.12.1 + 5.10: a computed name is delivered as the event
            // the document's names resolve it to (its own, the longest token
            // prefix of it the document writes, or its wildcard), and `_event.name`
            // is the whole name when the member is not called that.
            val sendEvent = resolveArrivingEvent(sendEventName)
            if (com.sce.runtime.SendHelper.isMeshTarget(_rt)) {
            // W3C SCXML 6.2.5: "sce:mesh" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "sce:mesh",
                eventName = sendEventName,
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_4",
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
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<send type='sce:mesh'> names a processor the host declared but never registered", "__send_4")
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
sendEvent,
sendEventName,
                sendData,
0L,
                "__send_4",
                AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_4")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_4")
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

    private fun onEntryOfS6() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:72 :: s6 :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // An event name that evaluates to nothing names no event: the same
            // failure as one that does not evaluate (test172).
            val sendEventName = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("(\"last.\" .. \"two\")", "'last.' + 'two'")))
            } catch (_: Exception) {
                ""
            }
            if (sendEventName.isEmpty()) {
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> eventexpr could not be evaluated to an event name", "__send_5")
                return@send true
            }
            // §scxml-C-1: a target expression's value is read as text — the
            // same reading C++ `resultToString` gives it.
            val _rt = try {
                valueToWireString(argEngine.evaluateExpr(argSid, com.sce.runtime.ScriptSource.lua("(\"#_scxml_\" .. _scxml_tostring(_sessionid))", "'#_scxml_' + _sessionid")))
            } catch (_: Exception) {
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> targetexpr could not be evaluated", "__send_5")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isInvalidTarget(_rt)) {
                // W3C SCXML 6.2 (test194): refused as a static one is.
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a target this processor cannot address", "__send_5")
                return@send true
            }
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, so there is no target to reach", "__send_5")
                return@send true
            }
            val sendData = ""
            val sendWireParams = emptyMap<String, List<String>>()
            // W3C SCXML 3.12.1 + 5.10: a computed name is delivered as the event
            // the document's names resolve it to (its own, the longest token
            // prefix of it the document writes, or its wildcard), and `_event.name`
            // is the whole name when the member is not called that.
            val sendEvent = resolveArrivingEvent(sendEventName)
            if (com.sce.runtime.SendHelper.isMeshTarget(_rt)) {
            // W3C SCXML 6.2.5: "sce:mesh" is served by the host,
            // which declared it to this build. Dispatch rather than refuse —
            // and take the whole send, because a processor the host serves
            // owns delivery; falling through would also enqueue the event
            // locally and the document would see the act twice.
            val hostRequest = HostSendRequest(
                processorType = "sce:mesh",
                eventName = sendEventName,
                target = _rt,
                content = "",
                params = sendWireParams,
                sendId = "__send_5",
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
            scheduleHostSend("__send_5", 20000L, hostRequest)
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
sendEvent,
sendEventName,
                sendData,
20000L,
                "__send_5",
                AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_5")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(AComputedEventNameIsMatchedLikeAnyOtherEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_5")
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
    // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:38 :: _machine
    override fun onExit(state: AComputedEventNameIsMatchedLikeAnyOtherState) {
        when (state) {
            is AComputedEventNameIsMatchedLikeAnyOtherState.Pass -> onExitOfPass()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S1 -> onExitOfS1()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S2 -> onExitOfS2()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S3 -> onExitOfS3()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S4 -> onExitOfS4()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S5 -> onExitOfS5()
            is AComputedEventNameIsMatchedLikeAnyOtherState.S6 -> onExitOfS6()
        }
    }


    private fun onExitOfPass() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:78 :: pass :: _state_body
    }

    private fun onExitOfS1() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:42 :: s1 :: _state_body
    }

    private fun onExitOfS2() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:48 :: s2 :: _state_body
    }

    private fun onExitOfS3() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:54 :: s3 :: _state_body
    }

    private fun onExitOfS4() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:60 :: s4 :: _state_body
    }

    private fun onExitOfS5() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:66 :: s5 :: _state_body
    }

    private fun onExitOfS6() {
                // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:72 :: s6 :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: a_computed_event_name_is_matched_like_any_other.scxml:38 :: _machine
    override fun executeTransitionContent(source: AComputedEventNameIsMatchedLikeAnyOtherState, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
