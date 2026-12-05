// SCE-GENERATED — DO NOT EDIT
// source-hash: ed1cd5fcc41f631f0a8d46e9be2b0941a6aaa96d0ed7aa727ad2b40e05d539d6
// source: static_donedata_record.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_donedata_record.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_donedata_record.scxml:13 :: _machine

package com.sce.integration.static_datamodel.static_donedata_record

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticDonedataRecordState : State {
    data object Counting : StaticDonedataRecordState
    data object Done : StaticDonedataRecordState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticDonedataRecordEvent : Event {
    data object Bump : StaticDonedataRecordEvent
    sealed interface Error : StaticDonedataRecordEvent {
        data object Execution : Error
    }
    data object Finish : StaticDonedataRecordEvent
}
// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: an `enum:ViewMode` datamodel value. */
enum class StaticDonedataRecordViewModeEnum(val declaredName: String) {
    MONTH("month"),
    WEEK("week"),
    DAY("day"),
    AGENDA_LIST("agenda_list");

    /** This value as a saved state writes it. */
    fun toSaved(): Any = declaredName

    /** The number the enum document declares for this value. */
    fun toUnderlying(): UByte = when (this) {
        MONTH -> 0u.toUByte()
        WEEK -> 1u.toUByte()
        DAY -> 2u.toUByte()
        AGENDA_LIST -> 3u.toUByte()
    }

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticDonedataRecordViewModeEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of ViewMode")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): StaticDonedataRecordViewModeEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
/** SCE Accepted Subset §2.15: a `record:View` datamodel value. */
data class StaticDonedataRecordViewRecord(val layout: StaticDonedataRecordViewModeEnum, val zoom: UByte) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("layout" to layout.toSaved(), "zoom" to SavedValues.of(zoom))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticDonedataRecordViewRecord = StaticDonedataRecordViewRecord(layout = StaticDonedataRecordViewModeEnum.fromSaved(SavedValues.field(value, what, "layout"), "$what.layout"), zoom = SavedValues.uint8(SavedValues.field(value, what, "zoom"), "$what.zoom"))
    }
}
// --- State Machine (W3C SCXML) ---

class StaticDonedataRecordStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticDonedataRecordState, StaticDonedataRecordEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `shown` datamodel variable, published (`sce:direction="out"`). */
    private var vShown: StaticDonedataRecordViewRecord = StaticDonedataRecordViewRecord(layout = StaticDonedataRecordViewModeEnum.DAY, zoom = 2.toUByte())

    /** What the published `shown` holds. */
    val shown: StaticDonedataRecordViewRecord get() = vShown

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val shown: StaticDonedataRecordViewRecord,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticDonedataRecordState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        shown = vShown,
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
        first = "fd144745a4a7d0c2313c4f28ec7184ffb7a698b5ed3361febe933a4c30ecea2b",
        revised = "ebd993c1f24e924115faaa5e255372a3b115e2f411bf7ecb2a7916d2d3f9d9d6",
        format2First = "d970d9ee33befac8cf9cc4a9714612ec08f38f4a62dfb180819023d45115ddd8",
        format2Revised = "1e9cc61e79646577eca59b39e3156b57111c0d74f7e15e1b9a14d676d63dcf21",
        records = listOf(
            RecordLineage(
                event = "view.shown",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                widened = listOf(
                ),
                holders = listOf(
                    RecordHolder("shown", false),
                ),
            ),
        ),
        enums = listOf(
            EnumLineage(
                key = "enum:enum_view_mode.scxml",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                holders = listOf(
                    EnumHolder("shown", "layout", false),
                ),
            ),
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
        variables += "shown" to vShown.toSaved()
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
        vShown = StaticDonedataRecordViewRecord.fromSaved(savedGrown.variable("shown"), "shown")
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
        StaticDonedataRecordViewRecord.fromSaved(savedGrown.variable("shown"), "shown")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticDonedataRecordState = StaticDonedataRecordState.Counting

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
    override fun isFinalState(state: StaticDonedataRecordState): Boolean = when (state) {
        is StaticDonedataRecordState.Done -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticDonedataRecordState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticDonedataRecordState, HistoryId>> =
            listOf(StateTarget(StaticDonedataRecordState.Counting))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: counting's transition 0, as the microstep reads it.
        val transitionCountingAt0 = EnabledTransition<StaticDonedataRecordState, HistoryId>(
            StaticDonedataRecordState.Counting,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: counting's transition 1, as the microstep reads it.
        val transitionCountingAt1 = EnabledTransition<StaticDonedataRecordState, HistoryId>(
            StaticDonedataRecordState.Counting,
            listOf(StateTarget(StaticDonedataRecordState.Done)),
            1,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticDonedataRecordState? = when (stateId) {
        "counting" -> StaticDonedataRecordState.Counting
        "done" -> StaticDonedataRecordState.Done
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticDonedataRecordState): String = when (state) {
        is StaticDonedataRecordState.Counting -> "counting"
        is StaticDonedataRecordState.Done -> "done"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticDonedataRecordState): Int = when (state) {
        is StaticDonedataRecordState.Counting -> 0
        is StaticDonedataRecordState.Done -> 1
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticDonedataRecordEvent? = when (name) {
        "bump" -> StaticDonedataRecordEvent.Bump
        "error.execution" -> StaticDonedataRecordEvent.Error.Execution
        "finish" -> StaticDonedataRecordEvent.Finish
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticDonedataRecordEvent): String? = when (event) {
        is StaticDonedataRecordEvent.Bump -> "bump"
        is StaticDonedataRecordEvent.Error.Execution -> "error.execution"
        is StaticDonedataRecordEvent.Finish -> "finish"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticDonedataRecordState, event: StaticDonedataRecordEvent?): EnabledTransition<StaticDonedataRecordState, HistoryId>? = when (state) {
        is StaticDonedataRecordState.Counting -> firstEnabledTransitionOfCounting(state, event)
        else -> null
    }


    // counting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfCounting(state: StaticDonedataRecordState, event: StaticDonedataRecordEvent?): EnabledTransition<StaticDonedataRecordState, HistoryId>? = when {
        event is StaticDonedataRecordEvent.Bump -> TransitionsPart0.transitionCountingAt0
        event is StaticDonedataRecordEvent.Finish -> TransitionsPart0.transitionCountingAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_donedata_record.scxml:13 :: _machine
    override fun onEntry(state: StaticDonedataRecordState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticDonedataRecordState.Counting -> onEntryOfCounting()
            is StaticDonedataRecordState.Done -> onEntryOfDone()
        }
    }


    private fun onEntryOfCounting() {
                // SCE-MAP: static_donedata_record.scxml:23 :: counting :: _state_body
    }

    private fun onEntryOfDone() {
                // SCE-MAP: static_donedata_record.scxml:30 :: done :: _state_body
                // W3C SCXML 5.5: Evaluate donedata for final state
                run {
                    var doneEventData = ""
                    // W3C SCXML 5.5: Evaluate <param> elements (C++ DoneDataHelper::evaluateParams pattern)
                    val doneParams = mutableMapOf<String, Any?>()
                    doneParams["layout"] = (vShown.layout).declaredName
                    doneParams["zoom"] = (vShown.zoom).toLong()
                    // §scxml-5.5: the pairs that survived, `{}` when none did
                    // (C++ DoneDataHelper::evaluateParams). Not left to
                    // buildJsonFromParams, whose empty answer is a <send>'s.
                    doneEventData = if (doneParams.isEmpty()) "{}" else buildJsonFromParams(doneParams)
                    // W3C SCXML 5.5 + 6.3.1: stash onto the engine so the invoking parent's
                    // startInvoke completion callback can lift the payload onto
                    // done.invoke.<id>._event.data. Mirrors C++ AOT stashDonedataAtFinal.
                    stashDonedataAtFinal(doneEventData)
                }
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_donedata_record.scxml:13 :: _machine
    override fun onExit(state: StaticDonedataRecordState) {
        when (state) {
            is StaticDonedataRecordState.Counting -> onExitOfCounting()
            is StaticDonedataRecordState.Done -> onExitOfDone()
        }
    }


    private fun onExitOfCounting() {
                // SCE-MAP: static_donedata_record.scxml:23 :: counting :: _state_body
    }

    private fun onExitOfDone() {
                // SCE-MAP: static_donedata_record.scxml:30 :: done :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_donedata_record.scxml:13 :: _machine
    override fun executeTransitionContent(source: StaticDonedataRecordState, transitionIndex: Int) {
        when (source) {
            is StaticDonedataRecordState.Counting -> transitionContentOfCounting(transitionIndex)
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
                // SCE-MAP: static_donedata_record.scxml:24 :: counting :: _transition_0

            if (try { vShown = vShown.copy(zoom = com.sce.forge.runtime.SceChecked.add(vShown.zoom, 1.toUByte())); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticDonedataRecordEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='shown.zoom'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vShown = vShown.copy(layout = StaticDonedataRecordViewModeEnum.AGENDA_LIST)
    }
}
