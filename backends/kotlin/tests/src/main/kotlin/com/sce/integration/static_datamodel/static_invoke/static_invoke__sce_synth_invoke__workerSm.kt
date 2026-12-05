// SCE-GENERATED — DO NOT EDIT
// source-hash: 6c24563782b1a1798a3688a58b73cc510d6ace06a06325c2ce9be989fbd2b1d2
// source: static_invoke.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_invoke.scxml#worker
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_invoke.scxml:35 :: _machine

package com.sce.integration.static_datamodel.static_invoke

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticInvokeSceSynthInvokeWorkerState : State {
    data object First : StaticInvokeSceSynthInvokeWorkerState
    data object Leaf : StaticInvokeSceSynthInvokeWorkerState
    data object Second : StaticInvokeSceSynthInvokeWorkerState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticInvokeSceSynthInvokeWorkerEvent : Event {
    data object A : StaticInvokeSceSynthInvokeWorkerEvent
    data object B : StaticInvokeSceSynthInvokeWorkerEvent
}
// --- State Machine (W3C SCXML) ---

class StaticInvokeSceSynthInvokeWorkerStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticInvokeSceSynthInvokeWorkerState, StaticInvokeSceSynthInvokeWorkerEvent>() {

    init {
        bindRootSessionId(sessionId)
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
        first = "688ad00d954ad9f35bdaa5eae06768a788173e0f8a8236e670efa68038781a6d",
        revised = "38159d9913b229e5a218bb8a42f452ceb1fa0452b7aef974b612de1e5fabbd74",
        format2First = "688ad00d954ad9f35bdaa5eae06768a788173e0f8a8236e670efa68038781a6d",
        format2Revised = "38159d9913b229e5a218bb8a42f452ceb1fa0452b7aef974b612de1e5fabbd74",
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
        return variables
    }

    override fun traceDatamodel(): String? = Json.write(savedVariables())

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
        enterSaved(savedGrown, wallNowMs)
    }

    /** [restore] at the host's wall clock now. */
    fun restore(saved: SavedState) = restore(saved, SavedState.wallClockMs())

    // docs/adr/0045: this machine as a child session of another's saved state —
    // saved with it, judged with it before anything is built, and restored in
    // place of initialized.
    override fun saveAsSession(wallNowMs: Long): SavedState = save(wallNowMs)

    override fun judgeAsSession(saved: SavedState) {
        val savedGrown = beginRestore(saved, savedShape)
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticInvokeSceSynthInvokeWorkerState = StaticInvokeSceSynthInvokeWorkerState.First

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
    override fun isFinalState(state: StaticInvokeSceSynthInvokeWorkerState): Boolean = when (state) {
        is StaticInvokeSceSynthInvokeWorkerState.Leaf -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticInvokeSceSynthInvokeWorkerState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticInvokeSceSynthInvokeWorkerState, HistoryId>> =
            listOf(StateTarget(StaticInvokeSceSynthInvokeWorkerState.First))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: first's transition 0, as the microstep reads it.
        val transitionFirstAt0 = EnabledTransition<StaticInvokeSceSynthInvokeWorkerState, HistoryId>(
            StaticInvokeSceSynthInvokeWorkerState.First,
            listOf(StateTarget(StaticInvokeSceSynthInvokeWorkerState.Second)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: second's transition 0, as the microstep reads it.
        val transitionSecondAt0 = EnabledTransition<StaticInvokeSceSynthInvokeWorkerState, HistoryId>(
            StaticInvokeSceSynthInvokeWorkerState.Second,
            listOf(StateTarget(StaticInvokeSceSynthInvokeWorkerState.Leaf)),
            0,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticInvokeSceSynthInvokeWorkerState? = when (stateId) {
        "first" -> StaticInvokeSceSynthInvokeWorkerState.First
        "leaf" -> StaticInvokeSceSynthInvokeWorkerState.Leaf
        "second" -> StaticInvokeSceSynthInvokeWorkerState.Second
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticInvokeSceSynthInvokeWorkerState): String = when (state) {
        is StaticInvokeSceSynthInvokeWorkerState.First -> "first"
        is StaticInvokeSceSynthInvokeWorkerState.Leaf -> "leaf"
        is StaticInvokeSceSynthInvokeWorkerState.Second -> "second"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticInvokeSceSynthInvokeWorkerState): Int = when (state) {
        is StaticInvokeSceSynthInvokeWorkerState.First -> 0
        is StaticInvokeSceSynthInvokeWorkerState.Leaf -> 2
        is StaticInvokeSceSynthInvokeWorkerState.Second -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticInvokeSceSynthInvokeWorkerEvent? = when (name) {
        "a" -> StaticInvokeSceSynthInvokeWorkerEvent.A
        "b" -> StaticInvokeSceSynthInvokeWorkerEvent.B
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticInvokeSceSynthInvokeWorkerEvent): String? = when (event) {
        is StaticInvokeSceSynthInvokeWorkerEvent.A -> "a"
        is StaticInvokeSceSynthInvokeWorkerEvent.B -> "b"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticInvokeSceSynthInvokeWorkerState, event: StaticInvokeSceSynthInvokeWorkerEvent?): EnabledTransition<StaticInvokeSceSynthInvokeWorkerState, HistoryId>? = when (state) {
        is StaticInvokeSceSynthInvokeWorkerState.First -> firstEnabledTransitionOfFirst(state, event)
        is StaticInvokeSceSynthInvokeWorkerState.Second -> firstEnabledTransitionOfSecond(state, event)
        else -> null
    }


    // first's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfFirst(state: StaticInvokeSceSynthInvokeWorkerState, event: StaticInvokeSceSynthInvokeWorkerEvent?): EnabledTransition<StaticInvokeSceSynthInvokeWorkerState, HistoryId>? = when {
        event is StaticInvokeSceSynthInvokeWorkerEvent.A -> TransitionsPart0.transitionFirstAt0
        else -> null
    }


    // second's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfSecond(state: StaticInvokeSceSynthInvokeWorkerState, event: StaticInvokeSceSynthInvokeWorkerEvent?): EnabledTransition<StaticInvokeSceSynthInvokeWorkerState, HistoryId>? = when {
        event is StaticInvokeSceSynthInvokeWorkerEvent.B -> TransitionsPart0.transitionSecondAt0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_invoke.scxml:35 :: _machine
    override fun onEntry(state: StaticInvokeSceSynthInvokeWorkerState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticInvokeSceSynthInvokeWorkerState.First -> onEntryOfFirst()
            is StaticInvokeSceSynthInvokeWorkerState.Leaf -> onEntryOfLeaf()
            is StaticInvokeSceSynthInvokeWorkerState.Second -> onEntryOfSecond()
        }
    }


    private fun onEntryOfFirst() {
                // SCE-MAP: static_invoke.scxml:36 :: first :: _state_body
    }

    private fun onEntryOfLeaf() {
                // SCE-MAP: static_invoke.scxml:42 :: leaf :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfSecond() {
                // SCE-MAP: static_invoke.scxml:39 :: second :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_invoke.scxml:35 :: _machine
    override fun onExit(state: StaticInvokeSceSynthInvokeWorkerState) {
        when (state) {
            is StaticInvokeSceSynthInvokeWorkerState.First -> onExitOfFirst()
            is StaticInvokeSceSynthInvokeWorkerState.Leaf -> onExitOfLeaf()
            is StaticInvokeSceSynthInvokeWorkerState.Second -> onExitOfSecond()
        }
    }


    private fun onExitOfFirst() {
                // SCE-MAP: static_invoke.scxml:36 :: first :: _state_body
    }

    private fun onExitOfLeaf() {
                // SCE-MAP: static_invoke.scxml:42 :: leaf :: _state_body
    }

    private fun onExitOfSecond() {
                // SCE-MAP: static_invoke.scxml:39 :: second :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_invoke.scxml:35 :: _machine
    override fun executeTransitionContent(source: StaticInvokeSceSynthInvokeWorkerState, transitionIndex: Int) {
        when (source) {
            else -> {}
        }
    }
}
