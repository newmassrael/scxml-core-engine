// SCE-GENERATED — DO NOT EDIT
// source-hash: cf6ae2ec7a9dcf06a600a99253dfa91aa8acb40faaf9c9e00187b10c22c927ba
// source: static_foreach.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_foreach.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_foreach.scxml:13 :: _machine

package com.sce.integration.static_datamodel.static_foreach

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticForeachState : State {
    data object Working : StaticForeachState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticForeachEvent : Event {
    data object A : StaticForeachEvent
    data object B : StaticForeachEvent
    data object C : StaticForeachEvent
    data object Clear : StaticForeachEvent
    data object Count : StaticForeachEvent
    data object Cross : StaticForeachEvent
    data object Double : StaticForeachEvent
    sealed interface Error : StaticForeachEvent {
        data object Execution : Error
    }
    data object Squeeze : StaticForeachEvent
    data object Sum : StaticForeachEvent
    data object Weigh : StaticForeachEvent
}
// --- State Machine (W3C SCXML) ---

class StaticForeachStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticForeachState, StaticForeachEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `picked` datamodel variable, published (`sce:direction="out"`). */
    private var vPicked: List<UByte> = emptyList()

    /** What the published `picked` holds. */
    val picked: List<UByte> get() = vPicked
    /** W3C SCXML 5.2: the `total` datamodel variable, published (`sce:direction="out"`). */
    private var vTotal: UInt = 0.toUInt()

    /** What the published `total` holds. */
    val total: UInt get() = vTotal
    /** W3C SCXML 5.2: the `weighted` datamodel variable, published (`sce:direction="out"`). */
    private var vWeighted: UInt = 0.toUInt()

    /** What the published `weighted` holds. */
    val weighted: UInt get() = vWeighted
    /** W3C SCXML 5.2: the `small` datamodel variable, published (`sce:direction="out"`). */
    private var vSmall: UByte = 0.toUByte()

    /** What the published `small` holds. */
    val small: UByte get() = vSmall
    /** W3C SCXML 5.2: the `crossings` datamodel variable, published (`sce:direction="out"`). */
    private var vCrossings: UInt = 0.toUInt()

    /** What the published `crossings` holds. */
    val crossings: UInt get() = vCrossings
    /** W3C SCXML 5.2: the `visited` datamodel variable, published (`sce:direction="out"`). */
    private var vVisited: UInt = 0.toUInt()

    /** What the published `visited` holds. */
    val visited: UInt get() = vVisited
    /** W3C SCXML 5.2: the `finished` datamodel variable, published (`sce:direction="out"`). */
    private var vFinished: UInt = 0.toUInt()

    /** What the published `finished` holds. */
    val finished: UInt get() = vFinished
    /** W3C SCXML 5.2: the `errors` datamodel variable, published (`sce:direction="out"`). */
    private var vErrors: UInt = 0.toUInt()

    /** What the published `errors` holds. */
    val errors: UInt get() = vErrors

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var total: UInt? = null
        var weighted: UInt? = null
        var small: UByte? = null
        var crossings: UInt? = null
        var visited: UInt? = null
        var finished: UInt? = null
        var errors: UInt? = null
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
        vPicked = emptyList()
        vTotal = params.total ?: (0.toUInt())
        vWeighted = params.weighted ?: (0.toUInt())
        vSmall = params.small ?: (0.toUByte())
        vCrossings = params.crossings ?: (0.toUInt())
        vVisited = params.visited ?: (0.toUInt())
        vFinished = params.finished ?: (0.toUInt())
        vErrors = params.errors ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val picked: List<UByte>,
        val total: UInt,
        val weighted: UInt,
        val small: UByte,
        val crossings: UInt,
        val visited: UInt,
        val finished: UInt,
        val errors: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticForeachState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        picked = vPicked,
        total = vTotal,
        weighted = vWeighted,
        small = vSmall,
        crossings = vCrossings,
        visited = vVisited,
        finished = vFinished,
        errors = vErrors,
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
        first = "9a550dcd196beac21c3a3402db563b982c37d0f7ef094afdc6f5cd8d7c71375f",
        revised = "c5cf66a11bd05de77e01ceaa0675c38b3551d147105fbb8e9542254dd6df39d4",
        format2First = "9a550dcd196beac21c3a3402db563b982c37d0f7ef094afdc6f5cd8d7c71375f",
        format2Revised = "c5cf66a11bd05de77e01ceaa0675c38b3551d147105fbb8e9542254dd6df39d4",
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
        variables += "picked" to SavedValues.list(vPicked) { SavedValues.of(it) }
        variables += "total" to SavedValues.of(vTotal)
        variables += "weighted" to SavedValues.of(vWeighted)
        variables += "small" to SavedValues.of(vSmall)
        variables += "crossings" to SavedValues.of(vCrossings)
        variables += "visited" to SavedValues.of(vVisited)
        variables += "finished" to SavedValues.of(vFinished)
        variables += "errors" to SavedValues.of(vErrors)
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
        vPicked = SavedValues.list(savedGrown.variable("picked"), "picked", 4) { e, w -> SavedValues.uint8(e, w) }
        vTotal = SavedValues.uint32(savedGrown.variable("total"), "total")
        vWeighted = SavedValues.uint32(savedGrown.variable("weighted"), "weighted")
        vSmall = SavedValues.uint8(savedGrown.variable("small"), "small")
        vCrossings = SavedValues.uint32(savedGrown.variable("crossings"), "crossings")
        vVisited = SavedValues.uint32(savedGrown.variable("visited"), "visited")
        vFinished = SavedValues.uint32(savedGrown.variable("finished"), "finished")
        vErrors = SavedValues.uint32(savedGrown.variable("errors"), "errors")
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
        SavedValues.list(savedGrown.variable("picked"), "picked", 4) { e, w -> SavedValues.uint8(e, w) }
        SavedValues.uint32(savedGrown.variable("total"), "total")
        SavedValues.uint32(savedGrown.variable("weighted"), "weighted")
        SavedValues.uint8(savedGrown.variable("small"), "small")
        SavedValues.uint32(savedGrown.variable("crossings"), "crossings")
        SavedValues.uint32(savedGrown.variable("visited"), "visited")
        SavedValues.uint32(savedGrown.variable("finished"), "finished")
        SavedValues.uint32(savedGrown.variable("errors"), "errors")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticForeachState = StaticForeachState.Working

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

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticForeachState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticForeachState, HistoryId>> =
            listOf(StateTarget(StaticForeachState.Working))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: working's transition 0, as the microstep reads it.
        val transitionWorkingAt0 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 1, as the microstep reads it.
        val transitionWorkingAt1 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 2, as the microstep reads it.
        val transitionWorkingAt2 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 3, as the microstep reads it.
        val transitionWorkingAt3 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 4, as the microstep reads it.
        val transitionWorkingAt4 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 5, as the microstep reads it.
        val transitionWorkingAt5 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 6, as the microstep reads it.
        val transitionWorkingAt6 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 7, as the microstep reads it.
        val transitionWorkingAt7 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            7,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 8, as the microstep reads it.
        val transitionWorkingAt8 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            8,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 9, as the microstep reads it.
        val transitionWorkingAt9 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            9,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: working's transition 10, as the microstep reads it.
        val transitionWorkingAt10 = EnabledTransition<StaticForeachState, HistoryId>(
            StaticForeachState.Working,
            emptyList(),
            10,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticForeachState? = when (stateId) {
        "working" -> StaticForeachState.Working
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticForeachState): String = when (state) {
        is StaticForeachState.Working -> "working"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticForeachState): Int = when (state) {
        is StaticForeachState.Working -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticForeachEvent? = when (name) {
        "a" -> StaticForeachEvent.A
        "b" -> StaticForeachEvent.B
        "c" -> StaticForeachEvent.C
        "clear" -> StaticForeachEvent.Clear
        "count" -> StaticForeachEvent.Count
        "cross" -> StaticForeachEvent.Cross
        "double" -> StaticForeachEvent.Double
        "error.execution" -> StaticForeachEvent.Error.Execution
        "squeeze" -> StaticForeachEvent.Squeeze
        "sum" -> StaticForeachEvent.Sum
        "weigh" -> StaticForeachEvent.Weigh
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticForeachEvent): String? = when (event) {
        is StaticForeachEvent.A -> "a"
        is StaticForeachEvent.B -> "b"
        is StaticForeachEvent.C -> "c"
        is StaticForeachEvent.Clear -> "clear"
        is StaticForeachEvent.Count -> "count"
        is StaticForeachEvent.Cross -> "cross"
        is StaticForeachEvent.Double -> "double"
        is StaticForeachEvent.Error.Execution -> "error.execution"
        is StaticForeachEvent.Squeeze -> "squeeze"
        is StaticForeachEvent.Sum -> "sum"
        is StaticForeachEvent.Weigh -> "weigh"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticForeachState, event: StaticForeachEvent?): EnabledTransition<StaticForeachState, HistoryId>? = when (state) {
        is StaticForeachState.Working -> firstEnabledTransitionOfWorking(state, event)
    }


    // working's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWorking(state: StaticForeachState, event: StaticForeachEvent?): EnabledTransition<StaticForeachState, HistoryId>? = when {
        event is StaticForeachEvent.A -> TransitionsPart0.transitionWorkingAt0
        event is StaticForeachEvent.B -> TransitionsPart0.transitionWorkingAt1
        event is StaticForeachEvent.C -> TransitionsPart0.transitionWorkingAt2
        event is StaticForeachEvent.Clear -> TransitionsPart0.transitionWorkingAt3
        event is StaticForeachEvent.Sum -> TransitionsPart0.transitionWorkingAt4
        event is StaticForeachEvent.Weigh -> TransitionsPart0.transitionWorkingAt5
        event is StaticForeachEvent.Squeeze -> TransitionsPart0.transitionWorkingAt6
        event is StaticForeachEvent.Double -> TransitionsPart0.transitionWorkingAt7
        event is StaticForeachEvent.Cross -> TransitionsPart0.transitionWorkingAt8
        event is StaticForeachEvent.Count -> TransitionsPart0.transitionWorkingAt9
        event is StaticForeachEvent.Error.Execution -> TransitionsPart0.transitionWorkingAt10
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_foreach.scxml:13 :: _machine
    override fun onEntry(state: StaticForeachState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticForeachState.Working -> onEntryOfWorking()
        }
    }


    private fun onEntryOfWorking() {
                // SCE-MAP: static_foreach.scxml:25 :: working :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_foreach.scxml:13 :: _machine
    override fun onExit(state: StaticForeachState) {
        when (state) {
            is StaticForeachState.Working -> onExitOfWorking()
        }
    }


    private fun onExitOfWorking() {
                // SCE-MAP: static_foreach.scxml:25 :: working :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_foreach.scxml:13 :: _machine
    override fun executeTransitionContent(source: StaticForeachState, transitionIndex: Int) {
        when (source) {
            is StaticForeachState.Working -> transitionContentOfWorking(transitionIndex)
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
            3 -> transitionContentOfWorkingAt3()
            4 -> transitionContentOfWorkingAt4()
            5 -> transitionContentOfWorkingAt5()
            6 -> transitionContentOfWorkingAt6()
            7 -> transitionContentOfWorkingAt7()
            8 -> transitionContentOfWorkingAt8()
            9 -> transitionContentOfWorkingAt9()
            10 -> transitionContentOfWorkingAt10()
            else -> {}
        }
    }


    private fun transitionContentOfWorkingAt0() {
                // SCE-MAP: static_foreach.scxml:26 :: working :: _transition_0

            if (if (vPicked.size < 4) { vPicked = vPicked + (100.toUByte()); false } else { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='picked'>: the list already holds its capacity of 4"); true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt1() {
                // SCE-MAP: static_foreach.scxml:27 :: working :: _transition_1

            if (if (vPicked.size < 4) { vPicked = vPicked + (200.toUByte()); false } else { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='picked'>: the list already holds its capacity of 4"); true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt2() {
                // SCE-MAP: static_foreach.scxml:28 :: working :: _transition_2

            if (if (vPicked.size < 4) { vPicked = vPicked + (5.toUByte()); false } else { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='picked'>: the list already holds its capacity of 4"); true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt3() {
                // SCE-MAP: static_foreach.scxml:29 :: working :: _transition_3

            vPicked = emptyList()
    }

    private fun transitionContentOfWorkingAt4() {
                // SCE-MAP: static_foreach.scxml:31 :: working :: _transition_4

            vTotal = 0.toUInt()


            for (v in vPicked) {

            if (try { vTotal = com.sce.forge.runtime.SceChecked.add(vTotal, v.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='total'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }

            if (try { vFinished = com.sce.forge.runtime.SceChecked.add(vFinished, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='finished'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt5() {
                // SCE-MAP: static_foreach.scxml:39 :: working :: _transition_5

            vWeighted = 0.toUInt()


            for ((sce_position_of_i, v) in vPicked.withIndex()) {
                @Suppress("UNUSED_VARIABLE") val i = sce_position_of_i.toUInt()

            if (try { vWeighted = com.sce.forge.runtime.SceChecked.add(vWeighted, com.sce.forge.runtime.SceChecked.mul(v.toUInt(), com.sce.forge.runtime.SceChecked.add(i, 1.toUInt()))); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='weighted'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }

            if (try { vFinished = com.sce.forge.runtime.SceChecked.add(vFinished, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='finished'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt6() {
                // SCE-MAP: static_foreach.scxml:49 :: working :: _transition_6

            vSmall = 0.toUByte()


            for (v in vPicked) {

            if (try { vSmall = com.sce.forge.runtime.SceChecked.add(vSmall, v); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='small'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }

            if (try { vFinished = com.sce.forge.runtime.SceChecked.add(vFinished, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='finished'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt7() {
                // SCE-MAP: static_foreach.scxml:58 :: working :: _transition_7


            for (v in vPicked) {

            if (if (vPicked.size < 4) { vPicked = vPicked + (v); false } else { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='picked'>: the list already holds its capacity of 4"); true }) {
                return
            }
            }

            if (try { vFinished = com.sce.forge.runtime.SceChecked.add(vFinished, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='finished'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt8() {
                // SCE-MAP: static_foreach.scxml:65 :: working :: _transition_8

            vCrossings = 0.toUInt()


            for ((sce_position_of_i, v) in vPicked.withIndex()) {
                @Suppress("UNUSED_VARIABLE") val i = sce_position_of_i.toUInt()


            for (w in vPicked) {

            if (try { vCrossings = com.sce.forge.runtime.SceChecked.add(vCrossings, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='crossings'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }
            }
    }

    private fun transitionContentOfWorkingAt9() {
                // SCE-MAP: static_foreach.scxml:74 :: working :: _transition_9

            vVisited = 0.toUInt()


            for ((sce_position_of_i, v) in vPicked.withIndex()) {
                @Suppress("UNUSED_VARIABLE") val i = sce_position_of_i.toUInt()

            if (try { vVisited = com.sce.forge.runtime.SceChecked.add(vVisited, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='visited'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }
    }

    private fun transitionContentOfWorkingAt10() {
                // SCE-MAP: static_foreach.scxml:80 :: working :: _transition_10

            if (try { vErrors = com.sce.forge.runtime.SceChecked.add(vErrors, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticForeachEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='errors'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
