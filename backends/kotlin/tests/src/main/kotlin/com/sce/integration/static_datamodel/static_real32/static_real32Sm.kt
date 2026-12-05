// SCE-GENERATED — DO NOT EDIT
// source-hash: 4db44bae0acab0119ccc40a6c515fe3afdae96c19c2afdae1a171be42d6a651f
// source: static_real32.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_real32.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_real32.scxml:30 :: _machine

package com.sce.integration.static_datamodel.static_real32

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticReal32State : State {
    data object Idle : StaticReal32State
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticReal32Event : Event {
    data object Bump : StaticReal32Event
    data object Drift : StaticReal32Event
    data object Halve : StaticReal32Event
    data object Keep : StaticReal32Event
    data object Keepwide : StaticReal32Event
    data object Mix : StaticReal32Event
    data object Sum : StaticReal32Event
    data object Widen : StaticReal32Event
}
// --- State Machine (W3C SCXML) ---

class StaticReal32StateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticReal32State, StaticReal32Event>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `level` datamodel variable, published (`sce:direction="out"`). */
    private var vLevel: Float = 16777216.0f

    /** What the published `level` holds. */
    val level: Float get() = vLevel
    /** W3C SCXML 5.2: the `tenth` datamodel variable, the machine's own. */
    private var vTenth: Float = 0.1f
    /** W3C SCXML 5.2: the `drift` datamodel variable, published (`sce:direction="out"`). */
    private var vDrift: Float = 0.0f

    /** What the published `drift` holds. */
    val drift: Float get() = vDrift
    /** W3C SCXML 5.2: the `wide` datamodel variable, published (`sce:direction="out"`). */
    private var vWide: Double = 0.0

    /** What the published `wide` holds. */
    val wide: Double get() = vWide
    /** W3C SCXML 5.2: the `samples` datamodel variable, published (`sce:direction="out"`). */
    private var vSamples: List<Float> = emptyList()

    /** What the published `samples` holds. */
    val samples: List<Float> get() = vSamples
    /** W3C SCXML 5.2: the `total` datamodel variable, published (`sce:direction="out"`). */
    private var vTotal: Float = 0.0f

    /** What the published `total` holds. */
    val total: Float get() = vTotal

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var level: Float? = null
        var tenth: Float? = null
        var drift: Float? = null
        var wide: Double? = null
        var total: Float? = null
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
        vLevel = params.level ?: (16777216.0f)
        vTenth = params.tenth ?: (0.1f)
        vDrift = params.drift ?: (0.0f)
        vWide = params.wide ?: (0.0)
        vSamples = emptyList()
        vTotal = params.total ?: (0.0f)
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val level: Float,
        val drift: Float,
        val wide: Double,
        val samples: List<Float>,
        val total: Float,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticReal32State>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        level = vLevel,
        drift = vDrift,
        wide = vWide,
        samples = vSamples,
        total = vTotal,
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
        first = "ce103af598245407b75ff596e5414dcff4a8677f8043802c3fdd2595e81c93cf",
        revised = "cba9826497a91c7df2559717d11ea335b8e1d44cd76259253a3e438ad2467068",
        format2First = "ce103af598245407b75ff596e5414dcff4a8677f8043802c3fdd2595e81c93cf",
        format2Revised = "cba9826497a91c7df2559717d11ea335b8e1d44cd76259253a3e438ad2467068",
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
        variables += "level" to SavedValues.of(vLevel)
        variables += "tenth" to SavedValues.of(vTenth)
        variables += "drift" to SavedValues.of(vDrift)
        variables += "wide" to SavedValues.of(vWide)
        variables += "samples" to SavedValues.list(vSamples) { SavedValues.of(it) }
        variables += "total" to SavedValues.of(vTotal)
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
        vLevel = SavedValues.float32(savedGrown.variable("level"), "level")
        vTenth = SavedValues.float32(savedGrown.variable("tenth"), "tenth")
        vDrift = SavedValues.float32(savedGrown.variable("drift"), "drift")
        vWide = SavedValues.float64(savedGrown.variable("wide"), "wide")
        vSamples = SavedValues.list(savedGrown.variable("samples"), "samples", 3) { e, w -> SavedValues.float32(e, w) }
        vTotal = SavedValues.float32(savedGrown.variable("total"), "total")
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
        SavedValues.float32(savedGrown.variable("level"), "level")
        SavedValues.float32(savedGrown.variable("tenth"), "tenth")
        SavedValues.float32(savedGrown.variable("drift"), "drift")
        SavedValues.float64(savedGrown.variable("wide"), "wide")
        SavedValues.list(savedGrown.variable("samples"), "samples", 3) { e, w -> SavedValues.float32(e, w) }
        SavedValues.float32(savedGrown.variable("total"), "total")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticReal32State = StaticReal32State.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticReal32State, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticReal32State, HistoryId>> =
            listOf(StateTarget(StaticReal32State.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticReal32State, HistoryId>(
            StaticReal32State.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticReal32State, HistoryId>(
            StaticReal32State.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticReal32State, HistoryId>(
            StaticReal32State.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticReal32State, HistoryId>(
            StaticReal32State.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 4, as the microstep reads it.
        val transitionIdleAt4 = EnabledTransition<StaticReal32State, HistoryId>(
            StaticReal32State.Idle,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 5, as the microstep reads it.
        val transitionIdleAt5 = EnabledTransition<StaticReal32State, HistoryId>(
            StaticReal32State.Idle,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 6, as the microstep reads it.
        val transitionIdleAt6 = EnabledTransition<StaticReal32State, HistoryId>(
            StaticReal32State.Idle,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 7, as the microstep reads it.
        val transitionIdleAt7 = EnabledTransition<StaticReal32State, HistoryId>(
            StaticReal32State.Idle,
            emptyList(),
            7,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticReal32State? = when (stateId) {
        "idle" -> StaticReal32State.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticReal32State): String = when (state) {
        is StaticReal32State.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticReal32State): Int = when (state) {
        is StaticReal32State.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticReal32Event? = when (name) {
        "bump" -> StaticReal32Event.Bump
        "drift" -> StaticReal32Event.Drift
        "halve" -> StaticReal32Event.Halve
        "keep" -> StaticReal32Event.Keep
        "keepwide" -> StaticReal32Event.Keepwide
        "mix" -> StaticReal32Event.Mix
        "sum" -> StaticReal32Event.Sum
        "widen" -> StaticReal32Event.Widen
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticReal32Event): String? = when (event) {
        is StaticReal32Event.Bump -> "bump"
        is StaticReal32Event.Drift -> "drift"
        is StaticReal32Event.Halve -> "halve"
        is StaticReal32Event.Keep -> "keep"
        is StaticReal32Event.Keepwide -> "keepwide"
        is StaticReal32Event.Mix -> "mix"
        is StaticReal32Event.Sum -> "sum"
        is StaticReal32Event.Widen -> "widen"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticReal32State, event: StaticReal32Event?): EnabledTransition<StaticReal32State, HistoryId>? = when (state) {
        is StaticReal32State.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticReal32State, event: StaticReal32Event?): EnabledTransition<StaticReal32State, HistoryId>? = when {
        event is StaticReal32Event.Bump -> TransitionsPart0.transitionIdleAt0
        event is StaticReal32Event.Halve -> TransitionsPart0.transitionIdleAt1
        event is StaticReal32Event.Drift -> TransitionsPart0.transitionIdleAt2
        event is StaticReal32Event.Widen -> TransitionsPart0.transitionIdleAt3
        event is StaticReal32Event.Mix -> TransitionsPart0.transitionIdleAt4
        event is StaticReal32Event.Keep -> TransitionsPart0.transitionIdleAt5
        event is StaticReal32Event.Keepwide -> TransitionsPart0.transitionIdleAt6
        event is StaticReal32Event.Sum -> TransitionsPart0.transitionIdleAt7
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_real32.scxml:30 :: _machine
    override fun onEntry(state: StaticReal32State, isDefaultEntry: Boolean) {
        when (state) {
            is StaticReal32State.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_real32.scxml:40 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_real32.scxml:30 :: _machine
    override fun onExit(state: StaticReal32State) {
        when (state) {
            is StaticReal32State.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_real32.scxml:40 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_real32.scxml:30 :: _machine
    override fun executeTransitionContent(source: StaticReal32State, transitionIndex: Int) {
        when (source) {
            is StaticReal32State.Idle -> transitionContentOfIdle(transitionIndex)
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
            1 -> transitionContentOfIdleAt1()
            2 -> transitionContentOfIdleAt2()
            3 -> transitionContentOfIdleAt3()
            4 -> transitionContentOfIdleAt4()
            5 -> transitionContentOfIdleAt5()
            6 -> transitionContentOfIdleAt6()
            7 -> transitionContentOfIdleAt7()
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: static_real32.scxml:42 :: idle :: _transition_0

            vLevel = vLevel + 1.0f
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_real32.scxml:46 :: idle :: _transition_1

            vLevel = vLevel / 2.0f
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_real32.scxml:50 :: idle :: _transition_2

            vDrift = vTenth + 0.2f
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_real32.scxml:54 :: idle :: _transition_3

            vWide = vTenth.toDouble()
    }

    private fun transitionContentOfIdleAt4() {
                // SCE-MAP: static_real32.scxml:61 :: idle :: _transition_4

            vWide = vTenth.toDouble() + 0.2
    }

    private fun transitionContentOfIdleAt5() {
                // SCE-MAP: static_real32.scxml:65 :: idle :: _transition_5

            if (if (vSamples.size < 3) { vSamples = vSamples + (vTenth + 0.2f); false } else { true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt6() {
                // SCE-MAP: static_real32.scxml:70 :: idle :: _transition_6

            if (if (vSamples.size < 3) { vSamples = vSamples + (vWide.toFloat()); false } else { true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt7() {
                // SCE-MAP: static_real32.scxml:74 :: idle :: _transition_7

            vTotal = 0.0f


            for (v in vSamples) {

            vTotal = vTotal + v
            }
    }
}
