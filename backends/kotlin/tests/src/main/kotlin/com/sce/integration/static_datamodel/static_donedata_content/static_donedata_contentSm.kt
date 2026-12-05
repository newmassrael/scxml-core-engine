// SCE-GENERATED — DO NOT EDIT
// source-hash: 9c33cffe7724bbb47c6e5a389cd6cf60a61f7f354defe25f5959c602498859f8
// source: static_donedata_content.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_donedata_content.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_donedata_content.scxml:22 :: _machine

package com.sce.integration.static_datamodel.static_donedata_content

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticDonedataContentState : State {
    data object Counting : StaticDonedataContentState
    data object Done : StaticDonedataContentState
    data object Lost : StaticDonedataContentState
    data object Named : StaticDonedataContentState
    data object Valued : StaticDonedataContentState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticDonedataContentEvent : Event {
    sealed interface Error : StaticDonedataContentEvent {
        data object Execution : Error
    }
    data object Finish : StaticDonedataContentEvent
    data object FinishLost : StaticDonedataContentEvent
    data object FinishText : StaticDonedataContentEvent
    data object FinishValue : StaticDonedataContentEvent
    data object Tick : StaticDonedataContentEvent
}
// --- State Machine (W3C SCXML) ---

class StaticDonedataContentStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticDonedataContentState, StaticDonedataContentEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `count` datamodel variable, published (`sce:direction="out"`). */
    private var vCount: UInt = 0.toUInt()

    /** What the published `count` holds. */
    val count: UInt get() = vCount
    /** W3C SCXML 5.2: the `label` datamodel variable, the machine's own. */
    private var vLabel: String = "tally"

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var count: UInt? = null
        var label: String? = null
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
        vCount = params.count ?: (0.toUInt())
        vLabel = params.label ?: ("tally")
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val count: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticDonedataContentState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        count = vCount,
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
        first = "e61d59da70b1aa48f4d6540ebd68da5b1b606474d9f1fdd93c9d10c9d2fa90e4",
        revised = "f9aabedc97ffc5a6ec9a10b5f043898f4f86a0ce8c168e2aa8dfe35c689cac1c",
        format2First = "e61d59da70b1aa48f4d6540ebd68da5b1b606474d9f1fdd93c9d10c9d2fa90e4",
        format2Revised = "f9aabedc97ffc5a6ec9a10b5f043898f4f86a0ce8c168e2aa8dfe35c689cac1c",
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
        variables += "count" to SavedValues.of(vCount)
        variables += "label" to SavedValues.of(vLabel)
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
        vCount = SavedValues.uint32(savedGrown.variable("count"), "count")
        vLabel = SavedValues.string(savedGrown.variable("label"), "label", 16)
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
        SavedValues.uint32(savedGrown.variable("count"), "count")
        SavedValues.string(savedGrown.variable("label"), "label", 16)
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticDonedataContentState = StaticDonedataContentState.Counting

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
    override fun isFinalState(state: StaticDonedataContentState): Boolean = when (state) {
        is StaticDonedataContentState.Done -> true
        is StaticDonedataContentState.Lost -> true
        is StaticDonedataContentState.Named -> true
        is StaticDonedataContentState.Valued -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticDonedataContentState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticDonedataContentState, HistoryId>> =
            listOf(StateTarget(StaticDonedataContentState.Counting))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: counting's transition 0, as the microstep reads it.
        val transitionCountingAt0 = EnabledTransition<StaticDonedataContentState, HistoryId>(
            StaticDonedataContentState.Counting,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: counting's transition 1, as the microstep reads it.
        val transitionCountingAt1 = EnabledTransition<StaticDonedataContentState, HistoryId>(
            StaticDonedataContentState.Counting,
            listOf(StateTarget(StaticDonedataContentState.Done)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: counting's transition 2, as the microstep reads it.
        val transitionCountingAt2 = EnabledTransition<StaticDonedataContentState, HistoryId>(
            StaticDonedataContentState.Counting,
            listOf(StateTarget(StaticDonedataContentState.Valued)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: counting's transition 3, as the microstep reads it.
        val transitionCountingAt3 = EnabledTransition<StaticDonedataContentState, HistoryId>(
            StaticDonedataContentState.Counting,
            listOf(StateTarget(StaticDonedataContentState.Named)),
            3,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: counting's transition 4, as the microstep reads it.
        val transitionCountingAt4 = EnabledTransition<StaticDonedataContentState, HistoryId>(
            StaticDonedataContentState.Counting,
            listOf(StateTarget(StaticDonedataContentState.Lost)),
            4,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticDonedataContentState? = when (stateId) {
        "counting" -> StaticDonedataContentState.Counting
        "done" -> StaticDonedataContentState.Done
        "lost" -> StaticDonedataContentState.Lost
        "named" -> StaticDonedataContentState.Named
        "valued" -> StaticDonedataContentState.Valued
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticDonedataContentState): String = when (state) {
        is StaticDonedataContentState.Counting -> "counting"
        is StaticDonedataContentState.Done -> "done"
        is StaticDonedataContentState.Lost -> "lost"
        is StaticDonedataContentState.Named -> "named"
        is StaticDonedataContentState.Valued -> "valued"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticDonedataContentState): Int = when (state) {
        is StaticDonedataContentState.Counting -> 0
        is StaticDonedataContentState.Done -> 1
        is StaticDonedataContentState.Lost -> 4
        is StaticDonedataContentState.Named -> 3
        is StaticDonedataContentState.Valued -> 2
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticDonedataContentEvent? = when (name) {
        "error.execution" -> StaticDonedataContentEvent.Error.Execution
        "finish" -> StaticDonedataContentEvent.Finish
        "finish_lost" -> StaticDonedataContentEvent.FinishLost
        "finish_text" -> StaticDonedataContentEvent.FinishText
        "finish_value" -> StaticDonedataContentEvent.FinishValue
        "tick" -> StaticDonedataContentEvent.Tick
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticDonedataContentEvent): String? = when (event) {
        is StaticDonedataContentEvent.Error.Execution -> "error.execution"
        is StaticDonedataContentEvent.Finish -> "finish"
        is StaticDonedataContentEvent.FinishLost -> "finish_lost"
        is StaticDonedataContentEvent.FinishText -> "finish_text"
        is StaticDonedataContentEvent.FinishValue -> "finish_value"
        is StaticDonedataContentEvent.Tick -> "tick"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticDonedataContentState, event: StaticDonedataContentEvent?): EnabledTransition<StaticDonedataContentState, HistoryId>? = when (state) {
        is StaticDonedataContentState.Counting -> firstEnabledTransitionOfCounting(state, event)
        else -> null
    }


    // counting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfCounting(state: StaticDonedataContentState, event: StaticDonedataContentEvent?): EnabledTransition<StaticDonedataContentState, HistoryId>? = when {
        event is StaticDonedataContentEvent.Tick -> TransitionsPart0.transitionCountingAt0
        event is StaticDonedataContentEvent.Finish -> TransitionsPart0.transitionCountingAt1
        event is StaticDonedataContentEvent.FinishValue -> TransitionsPart0.transitionCountingAt2
        event is StaticDonedataContentEvent.FinishText -> TransitionsPart0.transitionCountingAt3
        event is StaticDonedataContentEvent.FinishLost -> TransitionsPart0.transitionCountingAt4
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_donedata_content.scxml:22 :: _machine
    override fun onEntry(state: StaticDonedataContentState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticDonedataContentState.Counting -> onEntryOfCounting()
            is StaticDonedataContentState.Done -> onEntryOfDone()
            is StaticDonedataContentState.Lost -> onEntryOfLost()
            is StaticDonedataContentState.Named -> onEntryOfNamed()
            is StaticDonedataContentState.Valued -> onEntryOfValued()
        }
    }


    private fun onEntryOfCounting() {
                // SCE-MAP: static_donedata_content.scxml:28 :: counting :: _state_body
    }

    private fun onEntryOfDone() {
                // SCE-MAP: static_donedata_content.scxml:37 :: done :: _state_body
                // W3C SCXML 5.5: Evaluate donedata for final state
                run {
                    var doneEventData = ""
                    // W3C SCXML 5.5: inline text is the content value, finished at build time.
                    doneEventData = "\"42\""
                    // W3C SCXML 5.5 + 6.3.1: stash onto the engine so the invoking parent's
                    // startInvoke completion callback can lift the payload onto
                    // done.invoke.<id>._event.data. Mirrors C++ AOT stashDonedataAtFinal.
                    stashDonedataAtFinal(doneEventData)
                }
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfLost() {
                // SCE-MAP: static_donedata_content.scxml:52 :: lost :: _state_body
                // W3C SCXML 5.5: Evaluate donedata for final state
                run {
                    var doneEventData = ""
                    // W3C SCXML 5.5: the value of <content expr> is the done event's data.
                    doneEventData = try {
                        valueToJson((com.sce.forge.runtime.SceChecked.mul(vCount, 2000000000.toUInt())).toLong())
                    } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                        raisePlatformError(StaticDonedataContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<donedata> <content expr> failed to evaluate")
                        valueToJson("")
                    }
                    // W3C SCXML 5.5 + 6.3.1: stash onto the engine so the invoking parent's
                    // startInvoke completion callback can lift the payload onto
                    // done.invoke.<id>._event.data. Mirrors C++ AOT stashDonedataAtFinal.
                    stashDonedataAtFinal(doneEventData)
                }
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfNamed() {
                // SCE-MAP: static_donedata_content.scxml:47 :: named :: _state_body
                // W3C SCXML 5.5: Evaluate donedata for final state
                run {
                    var doneEventData = ""
                    // W3C SCXML 5.5: the value of <content expr> is the done event's data.
                    doneEventData = valueToJson(vLabel)
                    // W3C SCXML 5.5 + 6.3.1: stash onto the engine so the invoking parent's
                    // startInvoke completion callback can lift the payload onto
                    // done.invoke.<id>._event.data. Mirrors C++ AOT stashDonedataAtFinal.
                    stashDonedataAtFinal(doneEventData)
                }
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfValued() {
                // SCE-MAP: static_donedata_content.scxml:42 :: valued :: _state_body
                // W3C SCXML 5.5: Evaluate donedata for final state
                run {
                    var doneEventData = ""
                    // W3C SCXML 5.5: the value of <content expr> is the done event's data.
                    doneEventData = try {
                        valueToJson((com.sce.forge.runtime.SceChecked.mul(vCount, 2.toUInt())).toLong())
                    } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                        raisePlatformError(StaticDonedataContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<donedata> <content expr> failed to evaluate")
                        valueToJson("")
                    }
                    // W3C SCXML 5.5 + 6.3.1: stash onto the engine so the invoking parent's
                    // startInvoke completion callback can lift the payload onto
                    // done.invoke.<id>._event.data. Mirrors C++ AOT stashDonedataAtFinal.
                    stashDonedataAtFinal(doneEventData)
                }
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_donedata_content.scxml:22 :: _machine
    override fun onExit(state: StaticDonedataContentState) {
        when (state) {
            is StaticDonedataContentState.Counting -> onExitOfCounting()
            is StaticDonedataContentState.Done -> onExitOfDone()
            is StaticDonedataContentState.Lost -> onExitOfLost()
            is StaticDonedataContentState.Named -> onExitOfNamed()
            is StaticDonedataContentState.Valued -> onExitOfValued()
        }
    }


    private fun onExitOfCounting() {
                // SCE-MAP: static_donedata_content.scxml:28 :: counting :: _state_body
    }

    private fun onExitOfDone() {
                // SCE-MAP: static_donedata_content.scxml:37 :: done :: _state_body
    }

    private fun onExitOfLost() {
                // SCE-MAP: static_donedata_content.scxml:52 :: lost :: _state_body
    }

    private fun onExitOfNamed() {
                // SCE-MAP: static_donedata_content.scxml:47 :: named :: _state_body
    }

    private fun onExitOfValued() {
                // SCE-MAP: static_donedata_content.scxml:42 :: valued :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_donedata_content.scxml:22 :: _machine
    override fun executeTransitionContent(source: StaticDonedataContentState, transitionIndex: Int) {
        when (source) {
            is StaticDonedataContentState.Counting -> transitionContentOfCounting(transitionIndex)
            else -> {}
        }
    }


    // The content of `counting`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfCounting(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfCountingAt0()
            else -> {}
        }
    }


    private fun transitionContentOfCountingAt0() {
                // SCE-MAP: static_donedata_content.scxml:29 :: counting :: _transition_0

            if (try { vCount = com.sce.forge.runtime.SceChecked.add(vCount, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticDonedataContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='count'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
