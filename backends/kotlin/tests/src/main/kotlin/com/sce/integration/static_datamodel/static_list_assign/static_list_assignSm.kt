// SCE-GENERATED — DO NOT EDIT
// source-hash: 20bf5cdcf0bef845e9ba71e9624dba68249bf0dbaca4e5bc1cdac1ebb0962adb
// source: static_list_assign.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_list_assign.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_list_assign.scxml:21 :: _machine
@file:OptIn(ExperimentalUnsignedTypes::class)

package com.sce.integration.static_datamodel.static_list_assign

import com.sce.runtime.*
import com.sce.generated.day_repeat.*
import com.sce.generated.day_run.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticListAssignState : State {
    data object Showing : StaticListAssignState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticListAssignEvent : Event {
    data object All : StaticListAssignEvent
    data object Empty : StaticListAssignEvent
    sealed interface Error : StaticListAssignEvent {
        data object Execution : Error
    }
    data object Late : StaticListAssignEvent
    data object Overrun : StaticListAssignEvent
    data object Repeat : StaticListAssignEvent
    data object Show : StaticListAssignEvent
}
// --- State Machine (W3C SCXML) ---

class StaticListAssignStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticListAssignState, StaticListAssignEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `shown` datamodel variable, published (`sce:direction="out"`). */
    private var vShown: List<UByte> = emptyList()

    /** What the published `shown` holds. */
    val shown: List<UByte> get() = vShown
    /** W3C SCXML 5.2: the `first` datamodel variable, published (`sce:direction="out"`). */
    private var vFirst: UByte = 10.toUByte()

    /** What the published `first` holds. */
    val first: UByte get() = vFirst
    /** W3C SCXML 5.2: the `few` datamodel variable, published (`sce:direction="out"`). */
    private var vFew: List<UByte> = emptyList()

    /** What the published `few` holds. */
    val few: List<UByte> get() = vFew
    /** W3C SCXML 5.2: the `count` datamodel variable, published (`sce:direction="out"`). */
    private var vCount: UInt = 0.toUInt()

    /** What the published `count` holds. */
    val count: UInt get() = vCount
    /** W3C SCXML 5.2: the `size` datamodel variable, published (`sce:direction="out"`). */
    private var vSize: UInt = 0.toUInt()

    /** What the published `size` holds. */
    val size: UInt get() = vSize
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
        var first: UByte? = null
        var count: UInt? = null
        var size: UInt? = null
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
        vShown = emptyList()
        vFirst = params.first ?: (10.toUByte())
        vFew = emptyList()
        vCount = params.count ?: (0.toUInt())
        vSize = params.size ?: (0.toUInt())
        vRefusals = params.refusals ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val shown: List<UByte>,
        val first: UByte,
        val few: List<UByte>,
        val count: UInt,
        val size: UInt,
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
        val configuration: Set<StaticListAssignState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        shown = vShown,
        first = vFirst,
        few = vFew,
        count = vCount,
        size = vSize,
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
        first = "704ea29d83b5e4780aa3cc7bc865bc34003021157288ecd831acb8e6099dc5cd",
        revised = "ff760fa00992202918c7b80277a12dcd2910e7ab04f30611f9e7cd36d8bbd5f6",
        format2First = "704ea29d83b5e4780aa3cc7bc865bc34003021157288ecd831acb8e6099dc5cd",
        format2Revised = "ff760fa00992202918c7b80277a12dcd2910e7ab04f30611f9e7cd36d8bbd5f6",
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
        variables += "shown" to SavedValues.list(vShown) { SavedValues.of(it) }
        variables += "first" to SavedValues.of(vFirst)
        variables += "few" to SavedValues.list(vFew) { SavedValues.of(it) }
        variables += "count" to SavedValues.of(vCount)
        variables += "size" to SavedValues.of(vSize)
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
        vShown = SavedValues.list(savedGrown.variable("shown"), "shown", 8) { e, w -> SavedValues.uint8(e, w) }
        vFirst = SavedValues.uint8(savedGrown.variable("first"), "first")
        vFew = SavedValues.list(savedGrown.variable("few"), "few", 4) { e, w -> SavedValues.uint8(e, w) }
        vCount = SavedValues.uint32(savedGrown.variable("count"), "count")
        vSize = SavedValues.uint32(savedGrown.variable("size"), "size")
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
        SavedValues.list(savedGrown.variable("shown"), "shown", 8) { e, w -> SavedValues.uint8(e, w) }
        SavedValues.uint8(savedGrown.variable("first"), "first")
        SavedValues.list(savedGrown.variable("few"), "few", 4) { e, w -> SavedValues.uint8(e, w) }
        SavedValues.uint32(savedGrown.variable("count"), "count")
        SavedValues.uint32(savedGrown.variable("size"), "size")
        SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticListAssignState = StaticListAssignState.Showing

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
    override val documentInitialTargets: List<EntryTarget<StaticListAssignState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticListAssignState, HistoryId>> =
            listOf(StateTarget(StaticListAssignState.Showing))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: showing's transition 0, as the microstep reads it.
        val transitionShowingAt0 = EnabledTransition<StaticListAssignState, HistoryId>(
            StaticListAssignState.Showing,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: showing's transition 1, as the microstep reads it.
        val transitionShowingAt1 = EnabledTransition<StaticListAssignState, HistoryId>(
            StaticListAssignState.Showing,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: showing's transition 2, as the microstep reads it.
        val transitionShowingAt2 = EnabledTransition<StaticListAssignState, HistoryId>(
            StaticListAssignState.Showing,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: showing's transition 3, as the microstep reads it.
        val transitionShowingAt3 = EnabledTransition<StaticListAssignState, HistoryId>(
            StaticListAssignState.Showing,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: showing's transition 4, as the microstep reads it.
        val transitionShowingAt4 = EnabledTransition<StaticListAssignState, HistoryId>(
            StaticListAssignState.Showing,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: showing's transition 5, as the microstep reads it.
        val transitionShowingAt5 = EnabledTransition<StaticListAssignState, HistoryId>(
            StaticListAssignState.Showing,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: showing's transition 6, as the microstep reads it.
        val transitionShowingAt6 = EnabledTransition<StaticListAssignState, HistoryId>(
            StaticListAssignState.Showing,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticListAssignState? = when (stateId) {
        "showing" -> StaticListAssignState.Showing
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticListAssignState): String = when (state) {
        is StaticListAssignState.Showing -> "showing"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticListAssignState): Int = when (state) {
        is StaticListAssignState.Showing -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticListAssignEvent? = when (name) {
        "all" -> StaticListAssignEvent.All
        "empty" -> StaticListAssignEvent.Empty
        "error.execution" -> StaticListAssignEvent.Error.Execution
        "late" -> StaticListAssignEvent.Late
        "overrun" -> StaticListAssignEvent.Overrun
        "repeat" -> StaticListAssignEvent.Repeat
        "show" -> StaticListAssignEvent.Show
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticListAssignEvent): String? = when (event) {
        is StaticListAssignEvent.All -> "all"
        is StaticListAssignEvent.Empty -> "empty"
        is StaticListAssignEvent.Error.Execution -> "error.execution"
        is StaticListAssignEvent.Late -> "late"
        is StaticListAssignEvent.Overrun -> "overrun"
        is StaticListAssignEvent.Repeat -> "repeat"
        is StaticListAssignEvent.Show -> "show"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticListAssignState, event: StaticListAssignEvent?): EnabledTransition<StaticListAssignState, HistoryId>? = when (state) {
        is StaticListAssignState.Showing -> firstEnabledTransitionOfShowing(state, event)
    }


    // showing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfShowing(state: StaticListAssignState, event: StaticListAssignEvent?): EnabledTransition<StaticListAssignState, HistoryId>? = when {
        event is StaticListAssignEvent.Show -> TransitionsPart0.transitionShowingAt0
        event is StaticListAssignEvent.All -> TransitionsPart0.transitionShowingAt1
        event is StaticListAssignEvent.Empty -> TransitionsPart0.transitionShowingAt2
        event is StaticListAssignEvent.Repeat -> TransitionsPart0.transitionShowingAt3
        event is StaticListAssignEvent.Overrun -> TransitionsPart0.transitionShowingAt4
        event is StaticListAssignEvent.Late -> TransitionsPart0.transitionShowingAt5
        event is StaticListAssignEvent.Error.Execution -> TransitionsPart0.transitionShowingAt6
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_list_assign.scxml:21 :: _machine
    override fun onEntry(state: StaticListAssignState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticListAssignState.Showing -> onEntryOfShowing()
        }
    }


    private fun onEntryOfShowing() {
                // SCE-MAP: static_list_assign.scxml:33 :: showing :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_list_assign.scxml:21 :: _machine
    override fun onExit(state: StaticListAssignState) {
        when (state) {
            is StaticListAssignState.Showing -> onExitOfShowing()
        }
    }


    private fun onExitOfShowing() {
                // SCE-MAP: static_list_assign.scxml:33 :: showing :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_list_assign.scxml:21 :: _machine
    override fun executeTransitionContent(source: StaticListAssignState, transitionIndex: Int) {
        when (source) {
            is StaticListAssignState.Showing -> transitionContentOfShowing(transitionIndex)
        }
    }


    // The content of `showing`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfShowing(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfShowingAt0()
            1 -> transitionContentOfShowingAt1()
            2 -> transitionContentOfShowingAt2()
            3 -> transitionContentOfShowingAt3()
            4 -> transitionContentOfShowingAt4()
            5 -> transitionContentOfShowingAt5()
            6 -> transitionContentOfShowingAt6()
            else -> {}
        }
    }


    private fun transitionContentOfShowingAt0() {
                // SCE-MAP: static_list_assign.scxml:34 :: showing :: _transition_0

            if (try { vShown = com.sce.forge.runtime.SceChecked.within((com.sce.forge.runtime.SceChecked.take(dayRun(vFirst, 3.toUByte()))).toList(), 8); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticListAssignEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='shown'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vSize = vShown.size.toUInt()
    }

    private fun transitionContentOfShowingAt1() {
                // SCE-MAP: static_list_assign.scxml:38 :: showing :: _transition_1

            if (try { vShown = com.sce.forge.runtime.SceChecked.within((com.sce.forge.runtime.SceChecked.take(dayRun(vFirst, 8.toUByte()))).toList(), 8); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticListAssignEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='shown'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vSize = vShown.size.toUInt()
    }

    private fun transitionContentOfShowingAt2() {
                // SCE-MAP: static_list_assign.scxml:42 :: showing :: _transition_2

            if (try { vShown = com.sce.forge.runtime.SceChecked.within((com.sce.forge.runtime.SceChecked.take(dayRun(vFirst, 0.toUByte()))).toList(), 8); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticListAssignEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='shown'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vSize = vShown.size.toUInt()
    }

    private fun transitionContentOfShowingAt3() {
                // SCE-MAP: static_list_assign.scxml:46 :: showing :: _transition_3

            if (try { vFew = com.sce.forge.runtime.SceChecked.within((com.sce.forge.runtime.SceChecked.take(dayRepeat(vFirst, 3.toUByte()))).toList(), 4); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticListAssignEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='few'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vCount = vFew.size.toUInt()
    }

    private fun transitionContentOfShowingAt4() {
                // SCE-MAP: static_list_assign.scxml:50 :: showing :: _transition_4

            if (try { vFew = com.sce.forge.runtime.SceChecked.within((com.sce.forge.runtime.SceChecked.take(dayRepeat(vFirst, 5.toUByte()))).toList(), 4); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticListAssignEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='few'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vCount = vFew.size.toUInt()
    }

    private fun transitionContentOfShowingAt5() {
                // SCE-MAP: static_list_assign.scxml:54 :: showing :: _transition_5

            vFirst = 253.toUByte()
    }

    private fun transitionContentOfShowingAt6() {
                // SCE-MAP: static_list_assign.scxml:57 :: showing :: _transition_6

            if (try { vRefusals = com.sce.forge.runtime.SceChecked.add(vRefusals, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticListAssignEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='refusals'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
