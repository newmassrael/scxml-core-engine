// SCE-GENERATED — DO NOT EDIT
// source-hash: b892b99b4c72f0b2661148ec98483e383b01eefdb9a674d3f7f1ab1abfa7e452
// source: static_block_ends_list.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_block_ends_list.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_block_ends_list.scxml:17 :: _machine

package com.sce.integration.static_datamodel.static_block_ends_list

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticBlockEndsListState : State {
    data object Waiting : StaticBlockEndsListState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticBlockEndsListEvent : Event {
    sealed interface Error : StaticBlockEndsListEvent {
        data object Execution : Error
    }
    data object Pick : StaticBlockEndsListEvent
}
// --- State Machine (W3C SCXML) ---

class StaticBlockEndsListStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticBlockEndsListState, StaticBlockEndsListEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `picked` datamodel variable, published (`sce:direction="out"`). */
    private var vPicked: List<UByte> = emptyList()

    /** What the published `picked` holds. */
    val picked: List<UByte> get() = vPicked
    /** W3C SCXML 5.2: the `afterAppend` datamodel variable, published (`sce:direction="out"`). */
    private var vAfterAppend: UByte = 0.toUByte()

    /** What the published `afterAppend` holds. */
    val afterAppend: UByte get() = vAfterAppend
    /** W3C SCXML 5.2: the `errors` datamodel variable, published (`sce:direction="out"`). */
    private var vErrors: UByte = 0.toUByte()

    /** What the published `errors` holds. */
    val errors: UByte get() = vErrors

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var afterAppend: UByte? = null
        var errors: UByte? = null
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
        vAfterAppend = params.afterAppend ?: (0.toUByte())
        vErrors = params.errors ?: (0.toUByte())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val picked: List<UByte>,
        val afterAppend: UByte,
        val errors: UByte,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticBlockEndsListState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        picked = vPicked,
        afterAppend = vAfterAppend,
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
        first = "670c183cda40bb46e81808b12dca21830ecda45892b88b766b37c8ca951c6b57",
        revised = "477ce602987924dbcd2a95efc5be11a2493e2f18abd5c65d64c942bac07b5e90",
        format2First = "670c183cda40bb46e81808b12dca21830ecda45892b88b766b37c8ca951c6b57",
        format2Revised = "477ce602987924dbcd2a95efc5be11a2493e2f18abd5c65d64c942bac07b5e90",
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
        variables += "afterAppend" to SavedValues.of(vAfterAppend)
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
        vPicked = SavedValues.list(savedGrown.variable("picked"), "picked", 2) { e, w -> SavedValues.uint8(e, w) }
        vAfterAppend = SavedValues.uint8(savedGrown.variable("afterAppend"), "afterAppend")
        vErrors = SavedValues.uint8(savedGrown.variable("errors"), "errors")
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
        SavedValues.list(savedGrown.variable("picked"), "picked", 2) { e, w -> SavedValues.uint8(e, w) }
        SavedValues.uint8(savedGrown.variable("afterAppend"), "afterAppend")
        SavedValues.uint8(savedGrown.variable("errors"), "errors")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticBlockEndsListState = StaticBlockEndsListState.Waiting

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
    override val documentInitialTargets: List<EntryTarget<StaticBlockEndsListState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticBlockEndsListState, HistoryId>> =
            listOf(StateTarget(StaticBlockEndsListState.Waiting))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: waiting's transition 0, as the microstep reads it.
        val transitionWaitingAt0 = EnabledTransition<StaticBlockEndsListState, HistoryId>(
            StaticBlockEndsListState.Waiting,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: waiting's transition 1, as the microstep reads it.
        val transitionWaitingAt1 = EnabledTransition<StaticBlockEndsListState, HistoryId>(
            StaticBlockEndsListState.Waiting,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticBlockEndsListState? = when (stateId) {
        "waiting" -> StaticBlockEndsListState.Waiting
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticBlockEndsListState): String = when (state) {
        is StaticBlockEndsListState.Waiting -> "waiting"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticBlockEndsListState): Int = when (state) {
        is StaticBlockEndsListState.Waiting -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticBlockEndsListEvent? = when (name) {
        "error.execution" -> StaticBlockEndsListEvent.Error.Execution
        "pick" -> StaticBlockEndsListEvent.Pick
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticBlockEndsListEvent): String? = when (event) {
        is StaticBlockEndsListEvent.Error.Execution -> "error.execution"
        is StaticBlockEndsListEvent.Pick -> "pick"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticBlockEndsListState, event: StaticBlockEndsListEvent?): EnabledTransition<StaticBlockEndsListState, HistoryId>? = when (state) {
        is StaticBlockEndsListState.Waiting -> firstEnabledTransitionOfWaiting(state, event)
    }


    // waiting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWaiting(state: StaticBlockEndsListState, event: StaticBlockEndsListEvent?): EnabledTransition<StaticBlockEndsListState, HistoryId>? = when {
        event is StaticBlockEndsListEvent.Pick -> TransitionsPart0.transitionWaitingAt0
        event is StaticBlockEndsListEvent.Error.Execution -> TransitionsPart0.transitionWaitingAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_block_ends_list.scxml:17 :: _machine
    override fun onEntry(state: StaticBlockEndsListState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticBlockEndsListState.Waiting -> onEntryOfWaiting()
        }
    }


    private fun onEntryOfWaiting() {
                // SCE-MAP: static_block_ends_list.scxml:24 :: waiting :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_block_ends_list.scxml:17 :: _machine
    override fun onExit(state: StaticBlockEndsListState) {
        when (state) {
            is StaticBlockEndsListState.Waiting -> onExitOfWaiting()
        }
    }


    private fun onExitOfWaiting() {
                // SCE-MAP: static_block_ends_list.scxml:24 :: waiting :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_block_ends_list.scxml:17 :: _machine
    override fun executeTransitionContent(source: StaticBlockEndsListState, transitionIndex: Int) {
        when (source) {
            is StaticBlockEndsListState.Waiting -> transitionContentOfWaiting(transitionIndex)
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
            1 -> transitionContentOfWaitingAt1()
            else -> {}
        }
    }


    private fun transitionContentOfWaitingAt0() {
                // SCE-MAP: static_block_ends_list.scxml:25 :: waiting :: _transition_0

            if (if (vPicked.size < 2) { vPicked = vPicked + (7.toUByte()); false } else { raisePlatformError(StaticBlockEndsListEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='picked'>: the list already holds its capacity of 2"); true }) {
                return
            }

            if (try { vAfterAppend = com.sce.forge.runtime.SceChecked.add(vAfterAppend, 1.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBlockEndsListEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='afterAppend'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWaitingAt1() {
                // SCE-MAP: static_block_ends_list.scxml:29 :: waiting :: _transition_1

            if (try { vErrors = com.sce.forge.runtime.SceChecked.add(vErrors, 1.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBlockEndsListEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='errors'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
