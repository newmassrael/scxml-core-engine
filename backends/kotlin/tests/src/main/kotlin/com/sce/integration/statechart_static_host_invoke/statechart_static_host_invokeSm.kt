// SCE-GENERATED — DO NOT EDIT
// source-hash: c86b11468a988818b81479a8fa1b11be6b52e315d50f86e3d79b4e4fc5def4c1
// source: statechart_static_host_invoke.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/host_processor/statechart_static_host_invoke.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: statechart_static_host_invoke.scxml:44 :: _machine

package com.sce.integration.statechart_static_host_invoke

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StatechartStaticHostInvokeState : State {
    data object After : StatechartStaticHostInvokeState
    data object Failed : StatechartStaticHostInvokeState
    data object Idle : StatechartStaticHostInvokeState
    data object Working : StatechartStaticHostInvokeState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StatechartStaticHostInvokeEvent : Event {
    data object Bump : StatechartStaticHostInvokeEvent
    sealed interface Done : StatechartStaticHostInvokeEvent {
        sealed interface Invoke : Done {
            data object Self : Invoke
            data object H : Invoke
        }
    }
    sealed interface Error : StatechartStaticHostInvokeEvent {
        data object Execution : Error
        sealed interface Invoke : Error {
            data object Self : Invoke
            data object H : Invoke
        }
    }
    data object Leave : StatechartStaticHostInvokeEvent
    data object Start : StatechartStaticHostInvokeEvent
}
// --- State Machine (W3C SCXML) ---

class StatechartStaticHostInvokeStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StatechartStaticHostInvokeState, StatechartStaticHostInvokeEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `job` datamodel variable, the machine's own. */
    private var vJob: UInt = 7.toUInt()
    /** W3C SCXML 5.2: the `label` datamodel variable, the machine's own. */
    private var vLabel: String = "report"
    /** W3C SCXML 5.2: the `place` datamodel variable, the machine's own. */
    private var vPlace: String = "job://report"
    /** W3C SCXML 5.2: the `seen` datamodel variable, published (`sce:direction="out"`). */
    private var vSeen: UInt = 0.toUInt()

    /** What the published `seen` holds. */
    val seen: UInt get() = vSeen

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var job: UInt? = null
        var label: String? = null
        var place: String? = null
        var seen: UInt? = null
    }

    /**
     * §scxml-6.4: give this machine the values [params] carries, each as the
     * initial value of its variable in place of the one its `<data>` gives, so
     * that a variable declared after it whose initial value reads it reads the
     * handed value (docs/adr/0098). Called before [initialize].
     */
    fun acceptParams(params: InvokeParams) {
        acceptParamsPart0(params)
    }

    @Suppress("UNUSED_PARAMETER")
    private fun acceptParamsPart0(params: InvokeParams) {
        vJob = params.job ?: (7.toUInt())
        vLabel = params.label ?: ("report")
        vPlace = params.place ?: ("job://report")
        vSeen = params.seen ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val seen: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StatechartStaticHostInvokeState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        seen = vSeen,
    )

    private val _snapshot = kotlinx.coroutines.flow.MutableStateFlow(
        Snapshot(emptySet(), currentData(), false)
    )

    /**
     * The machine as the host sees it: one [Snapshot] per completed macrostep
     * (W3C SCXML Appendix D), never a state between two microsteps.
     *
     * Compose integration: `val s by sm.snapshot.collectAsState()`
     */
    val snapshot: kotlinx.coroutines.flow.StateFlow<Snapshot>
        get() = _snapshot

    override fun onMacrostepComplete(truncated: Boolean) {
        _snapshot.value = Snapshot(activeConfiguration, currentData(), truncated)
    }

    // ── SCE Accepted Subset §2.15: saving this machine, restoring it ─────────

    /**
     * What a saved state of this document is bound to: a state saved from a
     * document that renamed, re-typed or moved a state or a variable is
     * refused, one saved before a guard or an action changed is not, and one
     * saved at an earlier revision of a record schema is read with each field a
     * later revision added at its default.
     */
    val savedShape: SavedShape = SavedShape(
        first = "647781765f19981584d6277b376df1cb577a70c191c4983ee2d71737b9f93ac9",
        revised = "919f78480d6684c23f3346c8c52ce39ea292a6c52e231bbd5e748199175b2f42",
        format2First = "647781765f19981584d6277b376df1cb577a70c191c4983ee2d71737b9f93ac9",
        format2Revised = "919f78480d6684c23f3346c8c52ce39ea292a6c52e231bbd5e748199175b2f42",
        records = listOf(
        ),
        enums = listOf(
        ),
    )

    /**
     * This machine's whole state at the macrostep boundary it stands at —
     * every variable, the machine's own included, and where it stands — as
     * the `sce-saved-state` document every backend reads ([SavedState.toJson]).
     * Each delayed `<send>` still waiting is written as the moment it comes due
     * on the wall clock whose reading now is [wallNowMs], in milliseconds since
     * the Unix epoch.
     *
     * @throws StateRefusal for a machine that is not running, or whose last
     *   macrostep stopped at the microstep ceiling.
     */
    fun save(wallNowMs: Long): SavedState = savedState(savedShape, savedVariables(), wallNowMs)

    /**
     * Each `<data>` by its id with its value in the saved form, in declaration
     * order: what a saved state holds of the variables, and what a run trace says
     * of them once a step is over (docs/adr/0156, D17).
     */
    private fun savedVariables(): LinkedHashMap<String, Any?> {
        val variables = LinkedHashMap<String, Any?>()
        saveVariablesPart0(variables)
        return variables
    }

    override fun traceDatamodel(): String? = Json.write(savedVariables())

    private fun saveVariablesPart0(variables: MutableMap<String, Any?>) {
        variables += "job" to SavedValues.of(vJob)
        variables += "label" to SavedValues.of(vLabel)
        variables += "place" to SavedValues.of(vPlace)
        variables += "seen" to SavedValues.of(vSeen)
    }

    /** [save] at the host's wall clock now. */
    fun save(): SavedState = save(SavedState.wallClockMs())

    /**
     * Stand this machine where [saved] left one, in place of [initialize]: no
     * `<onentry>` runs and no `<data>` is evaluated, since the saved run
     * already did both. Every value is read before any is written, so a
     * refused restore leaves the machine as it was.
     *
     * The delayed sends [saved] holds are armed against this machine's `clock`,
     * which is installed before a restore as before [initialize]; [wallNowMs]
     * is what time it is on the wall clock the saved `due`s were written
     * against. A send comes due when its saved moment does, and one already due
     * comes due now.
     *
     * @throws StateRefusal for a machine that has already started, a state
     *   saved from a document of another shape, a configuration that is not
     *   one of this document, or a value its variable's type cannot hold.
     */
    fun restore(saved: SavedState, wallNowMs: Long) {
        // The state as one of this machine: each record saved at an earlier
        // revision of its schema holds the defaults of the fields added since.
        val savedGrown = beginRestore(saved, savedShape)
        // Every part is judged before any is written, so a refused value leaves
        // the machine as it was; then each part reads its values again and
        // writes them. A part answers no closure over the values it read: a
        // closure's captures are the arguments of a JVM method, at most 255
        // slots with a `Long` or a `Double` taking two, and a part of
        // `kotlin_method_items` variables passed that, so the class failed to
        // load (`ClassFormatError: Too many arguments in method signature`).
        judgeVariablesPart0(savedGrown)
        restoreVariablesPart0(savedGrown)
        enterSaved(savedGrown, wallNowMs)
    }

    // Writes this part's variables from [savedGrown], which every judge part
    // has already held to its variables' types.
    private fun restoreVariablesPart0(savedGrown: SavedState) {
        vJob = SavedValues.uint32(savedGrown.variable("job"), "job")
        vLabel = SavedValues.string(savedGrown.variable("label"), "label", 16)
        vPlace = SavedValues.string(savedGrown.variable("place"), "place", 16)
        vSeen = SavedValues.uint32(savedGrown.variable("seen"), "seen")
    }

    /** [restore] at the host's wall clock now. */
    fun restore(saved: SavedState) = restore(saved, SavedState.wallClockMs())

    // docs/adr/0045: this machine as a child session of another's saved state —
    // saved with it, judged with it before anything is built, and restored in
    // place of initialized.
    override fun saveAsSession(wallNowMs: Long): SavedState = save(wallNowMs)

    override fun judgeAsSession(saved: SavedState) {
        val savedGrown = beginRestore(saved, savedShape)
        judgeVariablesPart0(savedGrown)
    }

    private fun judgeVariablesPart0(savedGrown: SavedState) {
        SavedValues.uint32(savedGrown.variable("job"), "job")
        SavedValues.string(savedGrown.variable("label"), "label", 16)
        SavedValues.string(savedGrown.variable("place"), "place", 16)
        SavedValues.uint32(savedGrown.variable("seen"), "seen")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // §scxml-6.4.1: a saved state names the `<invoke>`s a declared host invoker
    // is running, and a restore starts each again from the request it saved. What
    // it may name is what the document hands to a host.
    override val staticHostInvokes: List<Triple<String, String, StatechartStaticHostInvokeState>> = listOf(
        Triple("x-sce-host", "h", StatechartStaticHostInvokeState.Working),
    )

    override val initialState: StatechartStaticHostInvokeState = StatechartStaticHostInvokeState.Idle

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

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StatechartStaticHostInvokeState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StatechartStaticHostInvokeState, HistoryId>> =
            listOf(StateTarget(StatechartStaticHostInvokeState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StatechartStaticHostInvokeState, HistoryId>(
            StatechartStaticHostInvokeState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StatechartStaticHostInvokeState, HistoryId>(
            StatechartStaticHostInvokeState.Idle,
            listOf(StateTarget(StatechartStaticHostInvokeState.Working)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: working's transition 0, as the microstep reads it.
        val transitionWorkingAt0 = EnabledTransition<StatechartStaticHostInvokeState, HistoryId>(
            StatechartStaticHostInvokeState.Working,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: working's transition 1, as the microstep reads it.
        val transitionWorkingAt1 = EnabledTransition<StatechartStaticHostInvokeState, HistoryId>(
            StatechartStaticHostInvokeState.Working,
            listOf(StateTarget(StatechartStaticHostInvokeState.After)),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: working's transition 2, as the microstep reads it.
        val transitionWorkingAt2 = EnabledTransition<StatechartStaticHostInvokeState, HistoryId>(
            StatechartStaticHostInvokeState.Working,
            listOf(StateTarget(StatechartStaticHostInvokeState.Failed)),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: working's transition 3, as the microstep reads it.
        val transitionWorkingAt3 = EnabledTransition<StatechartStaticHostInvokeState, HistoryId>(
            StatechartStaticHostInvokeState.Working,
            listOf(StateTarget(StatechartStaticHostInvokeState.Idle)),
            3,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StatechartStaticHostInvokeState? = when (stateId) {
        "after" -> StatechartStaticHostInvokeState.After
        "failed" -> StatechartStaticHostInvokeState.Failed
        "idle" -> StatechartStaticHostInvokeState.Idle
        "working" -> StatechartStaticHostInvokeState.Working
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StatechartStaticHostInvokeState): String = when (state) {
        is StatechartStaticHostInvokeState.After -> "after"
        is StatechartStaticHostInvokeState.Failed -> "failed"
        is StatechartStaticHostInvokeState.Idle -> "idle"
        is StatechartStaticHostInvokeState.Working -> "working"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StatechartStaticHostInvokeState): Int = when (state) {
        is StatechartStaticHostInvokeState.After -> 2
        is StatechartStaticHostInvokeState.Failed -> 3
        is StatechartStaticHostInvokeState.Idle -> 0
        is StatechartStaticHostInvokeState.Working -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StatechartStaticHostInvokeEvent? = when (name) {
        "bump" -> StatechartStaticHostInvokeEvent.Bump
        "done.invoke" -> StatechartStaticHostInvokeEvent.Done.Invoke.Self
        "done.invoke.h" -> StatechartStaticHostInvokeEvent.Done.Invoke.H
        "error.execution" -> StatechartStaticHostInvokeEvent.Error.Execution
        "error.invoke" -> StatechartStaticHostInvokeEvent.Error.Invoke.Self
        "error.invoke.h" -> StatechartStaticHostInvokeEvent.Error.Invoke.H
        "leave" -> StatechartStaticHostInvokeEvent.Leave
        "start" -> StatechartStaticHostInvokeEvent.Start
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StatechartStaticHostInvokeEvent): String? = when (event) {
        is StatechartStaticHostInvokeEvent.Bump -> "bump"
        is StatechartStaticHostInvokeEvent.Done.Invoke.Self -> "done.invoke"
        is StatechartStaticHostInvokeEvent.Done.Invoke.H -> "done.invoke.h"
        is StatechartStaticHostInvokeEvent.Error.Execution -> "error.execution"
        is StatechartStaticHostInvokeEvent.Error.Invoke.Self -> "error.invoke"
        is StatechartStaticHostInvokeEvent.Error.Invoke.H -> "error.invoke.h"
        is StatechartStaticHostInvokeEvent.Leave -> "leave"
        is StatechartStaticHostInvokeEvent.Start -> "start"
    }


    // W3C SCXML 6.4: these invokes are run by the host, so their `done.invoke`
    // is accepted only through `completeHostInvoke`.
    override val hostInvokeIds: Set<String> = setOf(
        "h",
    )





    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StatechartStaticHostInvokeState, event: StatechartStaticHostInvokeEvent?): EnabledTransition<StatechartStaticHostInvokeState, HistoryId>? = when (state) {
        is StatechartStaticHostInvokeState.Idle -> firstEnabledTransitionOfIdle(state, event)
        is StatechartStaticHostInvokeState.Working -> firstEnabledTransitionOfWorking(state, event)
        else -> null
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StatechartStaticHostInvokeState, event: StatechartStaticHostInvokeEvent?): EnabledTransition<StatechartStaticHostInvokeState, HistoryId>? = when {
        event is StatechartStaticHostInvokeEvent.Bump -> TransitionsPart0.transitionIdleAt0
        event is StatechartStaticHostInvokeEvent.Start -> TransitionsPart0.transitionIdleAt1
        else -> null
    }


    // working's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWorking(state: StatechartStaticHostInvokeState, event: StatechartStaticHostInvokeEvent?): EnabledTransition<StatechartStaticHostInvokeState, HistoryId>? = when {
        event is StatechartStaticHostInvokeEvent.Bump -> TransitionsPart0.transitionWorkingAt0
        event is StatechartStaticHostInvokeEvent.Done.Invoke.H -> TransitionsPart0.transitionWorkingAt1
        event is StatechartStaticHostInvokeEvent.Error.Invoke.H -> TransitionsPart0.transitionWorkingAt2
        event is StatechartStaticHostInvokeEvent.Leave -> TransitionsPart0.transitionWorkingAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: statechart_static_host_invoke.scxml:44 :: _machine
    override fun onEntry(state: StatechartStaticHostInvokeState, isDefaultEntry: Boolean) {
        when (state) {
            is StatechartStaticHostInvokeState.After -> onEntryOfAfter()
            is StatechartStaticHostInvokeState.Failed -> onEntryOfFailed()
            is StatechartStaticHostInvokeState.Idle -> onEntryOfIdle()
            is StatechartStaticHostInvokeState.Working -> onEntryOfWorking()
        }
    }


    private fun onEntryOfAfter() {
                // SCE-MAP: statechart_static_host_invoke.scxml:80 :: after :: _state_body
    }

    private fun onEntryOfFailed() {
                // SCE-MAP: statechart_static_host_invoke.scxml:81 :: failed :: _state_body
    }

    private fun onEntryOfIdle() {
                // SCE-MAP: statechart_static_host_invoke.scxml:54 :: idle :: _state_body
    }

    private fun onEntryOfWorking() {
                // SCE-MAP: statechart_static_host_invoke.scxml:61 :: working :: _state_body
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
                    val generatedInvokeId = "working.${System.identityHashCode(this)}.h"
                    deferInvoke(StatechartStaticHostInvokeState.Working, generatedInvokeId) {
                        val hostInvokeSrc: String = vPlace
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        run {
                            val v: Any? = (5000).toLong()
                            hostInvokeParams["_sce_deadline_ms"] =
                                (hostInvokeParams["_sce_deadline_ms"] ?: emptyList()) + valueToWireString(v)
                            putParam(hostInvokePayload, "_sce_deadline_ms", v)
                        }
                        run {
                            val v: Any? = vLabel
                            hostInvokeParams["label"] =
                                (hostInvokeParams["label"] ?: emptyList()) + valueToWireString(v)
                            putParam(hostInvokePayload, "label", v)
                        }
                        run {
                            val v: Any? = (vJob).toLong()
                            hostInvokeParams["job"] =
                                (hostInvokeParams["job"] ?: emptyList()) + valueToWireString(v)
                            putParam(hostInvokePayload, "job", v)
                        }
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "h",
                                src = hostInvokeSrc,
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = "payload"                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartStaticHostInvokeEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: statechart_static_host_invoke.scxml:44 :: _machine
    override fun onExit(state: StatechartStaticHostInvokeState) {
        when (state) {
            is StatechartStaticHostInvokeState.After -> onExitOfAfter()
            is StatechartStaticHostInvokeState.Failed -> onExitOfFailed()
            is StatechartStaticHostInvokeState.Idle -> onExitOfIdle()
            is StatechartStaticHostInvokeState.Working -> onExitOfWorking()
        }
    }


    private fun onExitOfAfter() {
                // SCE-MAP: statechart_static_host_invoke.scxml:80 :: after :: _state_body
    }

    private fun onExitOfFailed() {
                // SCE-MAP: statechart_static_host_invoke.scxml:81 :: failed :: _state_body
    }

    private fun onExitOfIdle() {
                // SCE-MAP: statechart_static_host_invoke.scxml:54 :: idle :: _state_body
    }

    private fun onExitOfWorking() {
                // SCE-MAP: statechart_static_host_invoke.scxml:61 :: working :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartStaticHostInvokeState.Working)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "h")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: statechart_static_host_invoke.scxml:44 :: _machine
    override fun executeTransitionContent(source: StatechartStaticHostInvokeState, transitionIndex: Int) {
        when (source) {
            is StatechartStaticHostInvokeState.Idle -> transitionContentOfIdle(transitionIndex)
            is StatechartStaticHostInvokeState.Working -> transitionContentOfWorking(transitionIndex)
            else -> {}
        }
    }


    // The content of `idle`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfIdle(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfIdleAt0()
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: statechart_static_host_invoke.scxml:55 :: idle :: _transition_0

            if (try { vJob = com.sce.forge.runtime.SceChecked.add(vJob, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StatechartStaticHostInvokeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='job'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    // The content of `working`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfWorking(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfWorkingAt0()
            1 -> transitionContentOfWorkingAt1()
            2 -> transitionContentOfWorkingAt2()
            else -> {}
        }
    }


    private fun transitionContentOfWorkingAt0() {
                // SCE-MAP: statechart_static_host_invoke.scxml:68 :: working :: _transition_0

            if (try { vJob = com.sce.forge.runtime.SceChecked.add(vJob, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StatechartStaticHostInvokeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='job'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt1() {
                // SCE-MAP: statechart_static_host_invoke.scxml:71 :: working :: _transition_1

            if (try { vSeen = com.sce.forge.runtime.SceChecked.add(com.sce.forge.runtime.SceChecked.mul(vSeen, 10.toUInt()), 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StatechartStaticHostInvokeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='seen'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt2() {
                // SCE-MAP: statechart_static_host_invoke.scxml:74 :: working :: _transition_2

            if (try { vSeen = com.sce.forge.runtime.SceChecked.add(com.sce.forge.runtime.SceChecked.mul(vSeen, 10.toUInt()), 2.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StatechartStaticHostInvokeEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='seen'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
