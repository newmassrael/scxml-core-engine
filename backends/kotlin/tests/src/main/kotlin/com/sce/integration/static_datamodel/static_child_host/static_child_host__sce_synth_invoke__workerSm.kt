// SCE-GENERATED — DO NOT EDIT
// source-hash: 92b3c1dba8ffee81c99285d659f4d2fce00ce4178bbceaf30fce4a252b2fbd5d
// source: static_child_host.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_child_host.scxml#worker
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_child_host.scxml:32 :: _machine

package com.sce.integration.static_datamodel.static_child_host

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticChildHostSceSynthInvokeWorkerState : State {
    data object First : StaticChildHostSceSynthInvokeWorkerState
    data object Leaf : StaticChildHostSceSynthInvokeWorkerState
    data object Second : StaticChildHostSceSynthInvokeWorkerState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticChildHostSceSynthInvokeWorkerEvent : Event {
    data object A : StaticChildHostSceSynthInvokeWorkerEvent
    data object B : StaticChildHostSceSynthInvokeWorkerEvent
}
// --- State Machine (W3C SCXML) ---

// ── W3C SCXML G.7: `<sce:action>` host dispatch ───────────────────────
/**
 * W3C SCXML G.7: host operations dispatched by `<sce:action>`.
 * The host supplies the side effects while the statechart keeps each
 * operation symbolic. No runtime script engine is involved.
 */
interface StaticChildHostSceSynthInvokeWorkerActions {
    fun finished(steps: UInt)
    fun started()
}

/**
 * [StaticChildHostSceSynthInvokeWorkerActions] that performs nothing and records every call in order —
 * the host a test drives the machine with. Read [calls] after the machine
 * has run; each call is compared by value.
 */
class RecordingStaticChildHostSceSynthInvokeWorkerActions : StaticChildHostSceSynthInvokeWorkerActions {
    /** One recorded host call. */
    sealed interface Call {
        data class Finished(val steps: UInt) : Call
        data object Started : Call
    }

    private val sceRecorded = mutableListOf<Call>()

    /** Every call so far, oldest first. */
    val calls: List<Call>
        get() = sceRecorded.toList()

    /** Forget the calls recorded so far. */
    fun clear() {
        sceRecorded.clear()
    }

    override fun finished(steps: UInt) {
        sceRecorded += Call.Finished(steps)
    }
    override fun started() {
        sceRecorded += Call.Started
    }
}


/**
 * The host a machine whose trace port is on calls in place of its own
 * (docs/adr/0156, D17): each act is told to the step that makes it, by its
 * name with its arguments in the saved form, and handed on to the host; a
 * child's host and an input, which are no acts, are handed on untold.
 */
private class TracedStaticChildHostSceSynthInvokeWorkerActions(
    val sceHost: StaticChildHostSceSynthInvokeWorkerActions,
    private val sceTell: (String, String?) -> Unit,
) : StaticChildHostSceSynthInvokeWorkerActions {

    override fun finished(steps: UInt) {
        val sceArguments = LinkedHashMap<String, Any?>()
        sceArguments["steps"] = SavedValues.of(steps)
        sceTell("finished", Json.write(sceArguments))
        sceHost.finished(steps)
    }

    override fun started() {
        sceTell("started", null)
        sceHost.started()
    }

    companion object {
        /**
         * The host a machine calls from now on: one that tells [tell] each act
         * and hands it on to [actions], or, for [tell] `null`, the host
         * [actions] stands in for (docs/adr/0156, D17).
         */
        fun told(actions: StaticChildHostSceSynthInvokeWorkerActions, tell: ((String, String?) -> Unit)?): StaticChildHostSceSynthInvokeWorkerActions {
            val host = if (actions is TracedStaticChildHostSceSynthInvokeWorkerActions) actions.sceHost else actions
            return if (tell == null) host else TracedStaticChildHostSceSynthInvokeWorkerActions(host, tell)
        }
    }
}

class StaticChildHostSceSynthInvokeWorkerStateMachine(
    /**
     * W3C SCXML G.7: the host implementation every `<sce:action>` in this
     * document calls directly (`actions.<op>(…)`) instead of the script
     * engine.
     *
     * A constructor parameter rather than a setter, because the initial
     * state's `<onentry>` can already perform an act — a host installed
     * afterwards would arrive one act too late. It leads the parameter list
     * so it stays in the same position whether or not this machine also
     * takes a script engine.
     */
    actions: StaticChildHostSceSynthInvokeWorkerActions,
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticChildHostSceSynthInvokeWorkerState, StaticChildHostSceSynthInvokeWorkerEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    /**
     * The host every act is handed to: the one this machine was built with, or,
     * while a trace port is set, one that tells each act to the step that makes
     * it and hands it on (docs/adr/0156, D17).
     */
    private var actions: StaticChildHostSceSynthInvokeWorkerActions = actions

    override fun tellTraceCalls(tell: ((String, String?) -> Unit)?) {
        actions = TracedStaticChildHostSceSynthInvokeWorkerActions.told(actions, tell)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `steps` datamodel variable, the machine's own. */
    private var vSteps: UInt = 0.toUInt()

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var steps: UInt? = null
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
        vSteps = params.steps ?: (0.toUInt())
    }

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticChildHostSceSynthInvokeWorkerState>,
        val truncated: Boolean,
    )

    private val _snapshot = kotlinx.coroutines.flow.MutableStateFlow(
        Snapshot(emptySet(), false)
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
        _snapshot.value = Snapshot(activeConfiguration, truncated)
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
        first = "ab673a2340c38fa1f96d8b689fa7e99f02da1f54896b58beb82fe1768df75d4f",
        revised = "8162d77c6da05a3991246dc77ee21b84f84edba5cf19a4c2177e0471f15b9678",
        format2First = "ab673a2340c38fa1f96d8b689fa7e99f02da1f54896b58beb82fe1768df75d4f",
        format2Revised = "8162d77c6da05a3991246dc77ee21b84f84edba5cf19a4c2177e0471f15b9678",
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
        variables += "steps" to SavedValues.of(vSteps)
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
        vSteps = SavedValues.uint32(savedGrown.variable("steps"), "steps")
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
        SavedValues.uint32(savedGrown.variable("steps"), "steps")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticChildHostSceSynthInvokeWorkerState = StaticChildHostSceSynthInvokeWorkerState.First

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
    override fun isFinalState(state: StaticChildHostSceSynthInvokeWorkerState): Boolean = when (state) {
        is StaticChildHostSceSynthInvokeWorkerState.Leaf -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticChildHostSceSynthInvokeWorkerState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticChildHostSceSynthInvokeWorkerState, HistoryId>> =
            listOf(StateTarget(StaticChildHostSceSynthInvokeWorkerState.First))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: first's transition 0, as the microstep reads it.
        val transitionFirstAt0 = EnabledTransition<StaticChildHostSceSynthInvokeWorkerState, HistoryId>(
            StaticChildHostSceSynthInvokeWorkerState.First,
            listOf(StateTarget(StaticChildHostSceSynthInvokeWorkerState.Second)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: second's transition 0, as the microstep reads it.
        val transitionSecondAt0 = EnabledTransition<StaticChildHostSceSynthInvokeWorkerState, HistoryId>(
            StaticChildHostSceSynthInvokeWorkerState.Second,
            listOf(StateTarget(StaticChildHostSceSynthInvokeWorkerState.Leaf)),
            0,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticChildHostSceSynthInvokeWorkerState? = when (stateId) {
        "first" -> StaticChildHostSceSynthInvokeWorkerState.First
        "leaf" -> StaticChildHostSceSynthInvokeWorkerState.Leaf
        "second" -> StaticChildHostSceSynthInvokeWorkerState.Second
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticChildHostSceSynthInvokeWorkerState): String = when (state) {
        is StaticChildHostSceSynthInvokeWorkerState.First -> "first"
        is StaticChildHostSceSynthInvokeWorkerState.Leaf -> "leaf"
        is StaticChildHostSceSynthInvokeWorkerState.Second -> "second"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticChildHostSceSynthInvokeWorkerState): Int = when (state) {
        is StaticChildHostSceSynthInvokeWorkerState.First -> 0
        is StaticChildHostSceSynthInvokeWorkerState.Leaf -> 2
        is StaticChildHostSceSynthInvokeWorkerState.Second -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticChildHostSceSynthInvokeWorkerEvent? = when (name) {
        "a" -> StaticChildHostSceSynthInvokeWorkerEvent.A
        "b" -> StaticChildHostSceSynthInvokeWorkerEvent.B
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticChildHostSceSynthInvokeWorkerEvent): String? = when (event) {
        is StaticChildHostSceSynthInvokeWorkerEvent.A -> "a"
        is StaticChildHostSceSynthInvokeWorkerEvent.B -> "b"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticChildHostSceSynthInvokeWorkerState, event: StaticChildHostSceSynthInvokeWorkerEvent?): EnabledTransition<StaticChildHostSceSynthInvokeWorkerState, HistoryId>? = when (state) {
        is StaticChildHostSceSynthInvokeWorkerState.First -> firstEnabledTransitionOfFirst(state, event)
        is StaticChildHostSceSynthInvokeWorkerState.Second -> firstEnabledTransitionOfSecond(state, event)
        else -> null
    }


    // first's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfFirst(state: StaticChildHostSceSynthInvokeWorkerState, event: StaticChildHostSceSynthInvokeWorkerEvent?): EnabledTransition<StaticChildHostSceSynthInvokeWorkerState, HistoryId>? = when {
        event is StaticChildHostSceSynthInvokeWorkerEvent.A -> TransitionsPart0.transitionFirstAt0
        else -> null
    }


    // second's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfSecond(state: StaticChildHostSceSynthInvokeWorkerState, event: StaticChildHostSceSynthInvokeWorkerEvent?): EnabledTransition<StaticChildHostSceSynthInvokeWorkerState, HistoryId>? = when {
        event is StaticChildHostSceSynthInvokeWorkerEvent.B -> TransitionsPart0.transitionSecondAt0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_child_host.scxml:32 :: _machine
    override fun onEntry(state: StaticChildHostSceSynthInvokeWorkerState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticChildHostSceSynthInvokeWorkerState.First -> onEntryOfFirst()
            is StaticChildHostSceSynthInvokeWorkerState.Leaf -> onEntryOfLeaf()
            is StaticChildHostSceSynthInvokeWorkerState.Second -> onEntryOfSecond()
        }
    }


    private fun onEntryOfFirst() {
                // SCE-MAP: static_child_host.scxml:37 :: first :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            // W3C SCXML G.7: <sce:action name="started">
            actions.started()
                }
    }

    private fun onEntryOfLeaf() {
                // SCE-MAP: static_child_host.scxml:53 :: leaf :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfSecond() {
                // SCE-MAP: static_child_host.scxml:45 :: second :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_child_host.scxml:32 :: _machine
    override fun onExit(state: StaticChildHostSceSynthInvokeWorkerState) {
        when (state) {
            is StaticChildHostSceSynthInvokeWorkerState.First -> onExitOfFirst()
            is StaticChildHostSceSynthInvokeWorkerState.Leaf -> onExitOfLeaf()
            is StaticChildHostSceSynthInvokeWorkerState.Second -> onExitOfSecond()
        }
    }


    private fun onExitOfFirst() {
                // SCE-MAP: static_child_host.scxml:37 :: first :: _state_body
    }

    private fun onExitOfLeaf() {
                // SCE-MAP: static_child_host.scxml:53 :: leaf :: _state_body
    }

    private fun onExitOfSecond() {
                // SCE-MAP: static_child_host.scxml:45 :: second :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_child_host.scxml:32 :: _machine
    override fun executeTransitionContent(source: StaticChildHostSceSynthInvokeWorkerState, transitionIndex: Int) {
        when (source) {
            is StaticChildHostSceSynthInvokeWorkerState.First -> transitionContentOfFirst(transitionIndex)
            is StaticChildHostSceSynthInvokeWorkerState.Second -> transitionContentOfSecond(transitionIndex)
            else -> {}
        }
    }


    // The content of `first`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfFirst(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfFirstAt0()
            else -> {}
        }
    }


    private fun transitionContentOfFirstAt0() {
                // SCE-MAP: static_child_host.scxml:41 :: first :: _transition_0

            if (try { vSteps = com.sce.forge.runtime.SceChecked.add(vSteps, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    // The content of `second`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfSecond(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfSecondAt0()
            else -> {}
        }
    }


    private fun transitionContentOfSecondAt0() {
                // SCE-MAP: static_child_host.scxml:46 :: second :: _transition_0

            if (try { vSteps = com.sce.forge.runtime.SceChecked.add(vSteps, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }

            // W3C SCXML G.7: <sce:action name="finished">
            actions.finished(vSteps)
    }
}
