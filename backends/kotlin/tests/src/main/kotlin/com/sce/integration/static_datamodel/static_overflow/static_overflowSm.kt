// SCE-GENERATED — DO NOT EDIT
// source-hash: 8d1d0253d66eaacc7401bbb05f2fc6f0a031e93c1e2c126eca32f9cee87315b2
// source: static_overflow.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_overflow.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_overflow.scxml:15 :: _machine

package com.sce.integration.static_datamodel.static_overflow

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticOverflowState : State {
    data object Probed : StaticOverflowState
    data object Waiting : StaticOverflowState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticOverflowEvent : Event {
    sealed interface Error : StaticOverflowEvent {
        data object Execution : Error
    }
    data object Probe : StaticOverflowEvent
    data object Up : StaticOverflowEvent
}
// --- State Machine (W3C SCXML) ---

class StaticOverflowStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticOverflowState, StaticOverflowEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `level` datamodel variable, published (`sce:direction="out"`). */
    private var vLevel: UByte = 250.toUByte()

    /** What the published `level` holds. */
    val level: UByte get() = vLevel
    /** W3C SCXML 5.2: the `refusals` datamodel variable, published (`sce:direction="out"`). */
    private var vRefusals: UInt = 0.toUInt()

    /** What the published `refusals` holds. */
    val refusals: UInt get() = vRefusals

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var level: UByte? = null
        var refusals: UInt? = null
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
        vLevel = params.level ?: (250.toUByte())
        vRefusals = params.refusals ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val level: UByte,
        val refusals: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticOverflowState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        level = vLevel,
        refusals = vRefusals,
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
        first = "36f152960236f7d9e2f8944e15cfae5bbe7d8b406bb28cf433b9deb7f761512e",
        revised = "c9149ea7ca6640067163c12b233a0cbbba485e8e488f6c63351c63b6c2823101",
        format2First = "36f152960236f7d9e2f8944e15cfae5bbe7d8b406bb28cf433b9deb7f761512e",
        format2Revised = "c9149ea7ca6640067163c12b233a0cbbba485e8e488f6c63351c63b6c2823101",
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
        variables += "refusals" to SavedValues.of(vRefusals)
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
        vLevel = SavedValues.uint8(savedGrown.variable("level"), "level")
        vRefusals = SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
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
        SavedValues.uint8(savedGrown.variable("level"), "level")
        SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticOverflowState = StaticOverflowState.Waiting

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
    override fun isFinalState(state: StaticOverflowState): Boolean = when (state) {
        is StaticOverflowState.Probed -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticOverflowState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticOverflowState, HistoryId>> =
            listOf(StateTarget(StaticOverflowState.Waiting))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: waiting's transition 0, as the microstep reads it.
        val transitionWaitingAt0 = EnabledTransition<StaticOverflowState, HistoryId>(
            StaticOverflowState.Waiting,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: waiting's transition 1, as the microstep reads it.
        val transitionWaitingAt1 = EnabledTransition<StaticOverflowState, HistoryId>(
            StaticOverflowState.Waiting,
            listOf(StateTarget(StaticOverflowState.Probed)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: waiting's transition 2, as the microstep reads it.
        val transitionWaitingAt2 = EnabledTransition<StaticOverflowState, HistoryId>(
            StaticOverflowState.Waiting,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticOverflowState? = when (stateId) {
        "probed" -> StaticOverflowState.Probed
        "waiting" -> StaticOverflowState.Waiting
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticOverflowState): String = when (state) {
        is StaticOverflowState.Probed -> "probed"
        is StaticOverflowState.Waiting -> "waiting"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticOverflowState): Int = when (state) {
        is StaticOverflowState.Probed -> 1
        is StaticOverflowState.Waiting -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticOverflowEvent? = when (name) {
        "error.execution" -> StaticOverflowEvent.Error.Execution
        "probe" -> StaticOverflowEvent.Probe
        "up" -> StaticOverflowEvent.Up
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticOverflowEvent): String? = when (event) {
        is StaticOverflowEvent.Error.Execution -> "error.execution"
        is StaticOverflowEvent.Probe -> "probe"
        is StaticOverflowEvent.Up -> "up"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticOverflowState, event: StaticOverflowEvent?): EnabledTransition<StaticOverflowState, HistoryId>? = when (state) {
        is StaticOverflowState.Waiting -> firstEnabledTransitionOfWaiting(state, event)
        else -> null
    }


    // waiting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWaiting(state: StaticOverflowState, event: StaticOverflowEvent?): EnabledTransition<StaticOverflowState, HistoryId>? = when {
        event is StaticOverflowEvent.Up -> TransitionsPart0.transitionWaitingAt0
        event is StaticOverflowEvent.Probe && (try { com.sce.forge.runtime.SceChecked.add(vLevel, 10.toUByte()) > 0.toUByte() } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticOverflowEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<transition cond='level + 10 > 0'>: an integer operation overflowed or failed"); false }) -> TransitionsPart0.transitionWaitingAt1
        event is StaticOverflowEvent.Error.Execution -> TransitionsPart0.transitionWaitingAt2
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_overflow.scxml:15 :: _machine
    override fun onEntry(state: StaticOverflowState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticOverflowState.Probed -> onEntryOfProbed()
            is StaticOverflowState.Waiting -> onEntryOfWaiting()
        }
    }


    private fun onEntryOfProbed() {
                // SCE-MAP: static_overflow.scxml:30 :: probed :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfWaiting() {
                // SCE-MAP: static_overflow.scxml:21 :: waiting :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_overflow.scxml:15 :: _machine
    override fun onExit(state: StaticOverflowState) {
        when (state) {
            is StaticOverflowState.Probed -> onExitOfProbed()
            is StaticOverflowState.Waiting -> onExitOfWaiting()
        }
    }


    private fun onExitOfProbed() {
                // SCE-MAP: static_overflow.scxml:30 :: probed :: _state_body
    }

    private fun onExitOfWaiting() {
                // SCE-MAP: static_overflow.scxml:21 :: waiting :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_overflow.scxml:15 :: _machine
    override fun executeTransitionContent(source: StaticOverflowState, transitionIndex: Int) {
        when (source) {
            is StaticOverflowState.Waiting -> transitionContentOfWaiting(transitionIndex)
            else -> {}
        }
    }


    // The content of `waiting`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfWaiting(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfWaitingAt0()
            2 -> transitionContentOfWaitingAt2()
            else -> {}
        }
    }


    private fun transitionContentOfWaitingAt0() {
                // SCE-MAP: static_overflow.scxml:22 :: waiting :: _transition_0

            if (try { vLevel = com.sce.forge.runtime.SceChecked.add(vLevel, 3.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticOverflowEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='level'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWaitingAt2() {
                // SCE-MAP: static_overflow.scxml:26 :: waiting :: _transition_2

            if (try { vRefusals = com.sce.forge.runtime.SceChecked.add(vRefusals, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticOverflowEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='refusals'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
