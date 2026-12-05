// SCE-GENERATED — DO NOT EDIT
// source-hash: f22832077a6cd021c09b97ee2e80636fb158be11272fa35289300c572bc0727f
// source: static_record_enum.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_record_enum.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_record_enum.scxml:13 :: _machine

package com.sce.integration.static_datamodel.static_record_enum

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticRecordEnumState : State {
    data object Viewing : StaticRecordEnumState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticRecordEnumEvent : Event {
    data object Agenda : StaticRecordEnumEvent
    data object Count : StaticRecordEnumEvent
    data object Forget : StaticRecordEnumEvent
    data object Lead : StaticRecordEnumEvent
    data object Month : StaticRecordEnumEvent
    data object Peek : StaticRecordEnumEvent
    data object Peeklast : StaticRecordEnumEvent
    data object Recall : StaticRecordEnumEvent
    data object Remember : StaticRecordEnumEvent
    data object Take : StaticRecordEnumEvent
    data object Takelast : StaticRecordEnumEvent
    data object Toggle : StaticRecordEnumEvent
    data object Zoom : StaticRecordEnumEvent
}
// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: an `enum:ViewMode` datamodel value. */
enum class StaticRecordEnumViewModeEnum(val declaredName: String) {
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
        fun fromSaved(value: Any?, what: String): StaticRecordEnumViewModeEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of ViewMode")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): StaticRecordEnumViewModeEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
/** SCE Accepted Subset §2.15: a `record:View` datamodel value. */
data class StaticRecordEnumViewRecord(val layout: StaticRecordEnumViewModeEnum, val zoom: UByte) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("layout" to layout.toSaved(), "zoom" to SavedValues.of(zoom))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticRecordEnumViewRecord = StaticRecordEnumViewRecord(layout = StaticRecordEnumViewModeEnum.fromSaved(SavedValues.field(value, what, "layout"), "$what.layout"), zoom = SavedValues.uint8(SavedValues.field(value, what, "zoom"), "$what.zoom"))
    }
}
// --- State Machine (W3C SCXML) ---

class StaticRecordEnumStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticRecordEnumState, StaticRecordEnumEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `shown` datamodel variable, published (`sce:direction="out"`). */
    private var vShown: StaticRecordEnumViewRecord = StaticRecordEnumViewRecord(layout = StaticRecordEnumViewModeEnum.MONTH, zoom = 1.toUByte())

    /** What the published `shown` holds. */
    val shown: StaticRecordEnumViewRecord get() = vShown
    /** W3C SCXML 5.2: the `seen` datamodel variable, published (`sce:direction="out"`). */
    private var vSeen: List<StaticRecordEnumViewRecord> = emptyList()

    /** What the published `seen` holds. */
    val seen: List<StaticRecordEnumViewRecord> get() = vSeen
    /** W3C SCXML 5.2: the `weeks` datamodel variable, published (`sce:direction="out"`). */
    private var vWeeks: UInt = 0.toUInt()

    /** What the published `weeks` holds. */
    val weeks: UInt get() = vWeeks
    /** W3C SCXML 5.2: the `flips` datamodel variable, published (`sce:direction="out"`). */
    private var vFlips: UInt = 0.toUInt()

    /** What the published `flips` holds. */
    val flips: UInt get() = vFlips
    /** W3C SCXML 5.2: the `leads` datamodel variable, published (`sce:direction="out"`). */
    private var vLeads: UInt = 0.toUInt()

    /** What the published `leads` holds. */
    val leads: UInt get() = vLeads

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var weeks: UInt? = null
        var flips: UInt? = null
        var leads: UInt? = null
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
        vShown = StaticRecordEnumViewRecord(layout = StaticRecordEnumViewModeEnum.MONTH, zoom = 1.toUByte())
        vSeen = emptyList()
        vWeeks = params.weeks ?: (0.toUInt())
        vFlips = params.flips ?: (0.toUInt())
        vLeads = params.leads ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val shown: StaticRecordEnumViewRecord,
        val seen: List<StaticRecordEnumViewRecord>,
        val weeks: UInt,
        val flips: UInt,
        val leads: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticRecordEnumState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        shown = vShown,
        seen = vSeen,
        weeks = vWeeks,
        flips = vFlips,
        leads = vLeads,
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
        first = "5badf5f6ffa55e8a6f26846fbf63d8ca259130207872c648bab3f3409f8e1f2d",
        revised = "eff355fd92e600e6884c26774ee3427b6462f1bc44eea6ef5815eed90de08699",
        format2First = "53ac1c2171b6036049abade6e69f7a185458bd5da1cbdcbcb4f7d189f01e7223",
        format2Revised = "22904e1b1af8b2718c84d1c67c153536ef878fcce7962c8e3b46bade94c12474",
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
                    RecordHolder("seen", true),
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
                    EnumHolder("seen", "layout", true),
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
        variables += "seen" to SavedValues.list(vSeen) { it.toSaved() }
        variables += "weeks" to SavedValues.of(vWeeks)
        variables += "flips" to SavedValues.of(vFlips)
        variables += "leads" to SavedValues.of(vLeads)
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
        vShown = StaticRecordEnumViewRecord.fromSaved(savedGrown.variable("shown"), "shown")
        vSeen = SavedValues.list(savedGrown.variable("seen"), "seen", 4) { e, w -> StaticRecordEnumViewRecord.fromSaved(e, w) }
        vWeeks = SavedValues.uint32(savedGrown.variable("weeks"), "weeks")
        vFlips = SavedValues.uint32(savedGrown.variable("flips"), "flips")
        vLeads = SavedValues.uint32(savedGrown.variable("leads"), "leads")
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
        StaticRecordEnumViewRecord.fromSaved(savedGrown.variable("shown"), "shown")
        SavedValues.list(savedGrown.variable("seen"), "seen", 4) { e, w -> StaticRecordEnumViewRecord.fromSaved(e, w) }
        SavedValues.uint32(savedGrown.variable("weeks"), "weeks")
        SavedValues.uint32(savedGrown.variable("flips"), "flips")
        SavedValues.uint32(savedGrown.variable("leads"), "leads")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticRecordEnumState = StaticRecordEnumState.Viewing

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
    override val documentInitialTargets: List<EntryTarget<StaticRecordEnumState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticRecordEnumState, HistoryId>> =
            listOf(StateTarget(StaticRecordEnumState.Viewing))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: viewing's transition 0, as the microstep reads it.
        val transitionViewingAt0 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 1, as the microstep reads it.
        val transitionViewingAt1 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 2, as the microstep reads it.
        val transitionViewingAt2 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 3, as the microstep reads it.
        val transitionViewingAt3 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 4, as the microstep reads it.
        val transitionViewingAt4 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 5, as the microstep reads it.
        val transitionViewingAt5 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 6, as the microstep reads it.
        val transitionViewingAt6 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 7, as the microstep reads it.
        val transitionViewingAt7 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            7,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 8, as the microstep reads it.
        val transitionViewingAt8 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            8,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 9, as the microstep reads it.
        val transitionViewingAt9 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            9,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 10, as the microstep reads it.
        val transitionViewingAt10 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            10,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 11, as the microstep reads it.
        val transitionViewingAt11 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            11,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 12, as the microstep reads it.
        val transitionViewingAt12 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            12,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 13, as the microstep reads it.
        val transitionViewingAt13 = EnabledTransition<StaticRecordEnumState, HistoryId>(
            StaticRecordEnumState.Viewing,
            emptyList(),
            13,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticRecordEnumState? = when (stateId) {
        "viewing" -> StaticRecordEnumState.Viewing
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticRecordEnumState): String = when (state) {
        is StaticRecordEnumState.Viewing -> "viewing"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticRecordEnumState): Int = when (state) {
        is StaticRecordEnumState.Viewing -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticRecordEnumEvent? = when (name) {
        "agenda" -> StaticRecordEnumEvent.Agenda
        "count" -> StaticRecordEnumEvent.Count
        "forget" -> StaticRecordEnumEvent.Forget
        "lead" -> StaticRecordEnumEvent.Lead
        "month" -> StaticRecordEnumEvent.Month
        "peek" -> StaticRecordEnumEvent.Peek
        "peeklast" -> StaticRecordEnumEvent.Peeklast
        "recall" -> StaticRecordEnumEvent.Recall
        "remember" -> StaticRecordEnumEvent.Remember
        "take" -> StaticRecordEnumEvent.Take
        "takelast" -> StaticRecordEnumEvent.Takelast
        "toggle" -> StaticRecordEnumEvent.Toggle
        "zoom" -> StaticRecordEnumEvent.Zoom
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticRecordEnumEvent): String? = when (event) {
        is StaticRecordEnumEvent.Agenda -> "agenda"
        is StaticRecordEnumEvent.Count -> "count"
        is StaticRecordEnumEvent.Forget -> "forget"
        is StaticRecordEnumEvent.Lead -> "lead"
        is StaticRecordEnumEvent.Month -> "month"
        is StaticRecordEnumEvent.Peek -> "peek"
        is StaticRecordEnumEvent.Peeklast -> "peeklast"
        is StaticRecordEnumEvent.Recall -> "recall"
        is StaticRecordEnumEvent.Remember -> "remember"
        is StaticRecordEnumEvent.Take -> "take"
        is StaticRecordEnumEvent.Takelast -> "takelast"
        is StaticRecordEnumEvent.Toggle -> "toggle"
        is StaticRecordEnumEvent.Zoom -> "zoom"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticRecordEnumState, event: StaticRecordEnumEvent?): EnabledTransition<StaticRecordEnumState, HistoryId>? = when (state) {
        is StaticRecordEnumState.Viewing -> firstEnabledTransitionOfViewing(state, event)
    }


    // viewing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfViewing(state: StaticRecordEnumState, event: StaticRecordEnumEvent?): EnabledTransition<StaticRecordEnumState, HistoryId>? = when {
        event is StaticRecordEnumEvent.Toggle && vShown.layout == StaticRecordEnumViewModeEnum.MONTH -> TransitionsPart0.transitionViewingAt0
        event is StaticRecordEnumEvent.Toggle && vShown.layout == StaticRecordEnumViewModeEnum.WEEK -> TransitionsPart0.transitionViewingAt1
        event is StaticRecordEnumEvent.Agenda -> TransitionsPart0.transitionViewingAt2
        event is StaticRecordEnumEvent.Month -> TransitionsPart0.transitionViewingAt3
        event is StaticRecordEnumEvent.Zoom -> TransitionsPart0.transitionViewingAt4
        event is StaticRecordEnumEvent.Remember -> TransitionsPart0.transitionViewingAt5
        event is StaticRecordEnumEvent.Count -> TransitionsPart0.transitionViewingAt6
        event is StaticRecordEnumEvent.Recall -> TransitionsPart0.transitionViewingAt7
        event is StaticRecordEnumEvent.Peek -> TransitionsPart0.transitionViewingAt8
        event is StaticRecordEnumEvent.Peeklast -> TransitionsPart0.transitionViewingAt9
        event is StaticRecordEnumEvent.Lead && (try { com.sce.forge.runtime.SceChecked.at(vSeen, 0.toLong()).layout == StaticRecordEnumViewModeEnum.WEEK } catch (_: com.sce.forge.runtime.AlgorithmFailure) { false }) -> TransitionsPart0.transitionViewingAt10
        event is StaticRecordEnumEvent.Take -> TransitionsPart0.transitionViewingAt11
        event is StaticRecordEnumEvent.Takelast -> TransitionsPart0.transitionViewingAt12
        event is StaticRecordEnumEvent.Forget -> TransitionsPart0.transitionViewingAt13
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_record_enum.scxml:13 :: _machine
    override fun onEntry(state: StaticRecordEnumState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticRecordEnumState.Viewing -> onEntryOfViewing()
        }
    }


    private fun onEntryOfViewing() {
                // SCE-MAP: static_record_enum.scxml:27 :: viewing :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_record_enum.scxml:13 :: _machine
    override fun onExit(state: StaticRecordEnumState) {
        when (state) {
            is StaticRecordEnumState.Viewing -> onExitOfViewing()
        }
    }


    private fun onExitOfViewing() {
                // SCE-MAP: static_record_enum.scxml:27 :: viewing :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_record_enum.scxml:13 :: _machine
    override fun executeTransitionContent(source: StaticRecordEnumState, transitionIndex: Int) {
        when (source) {
            is StaticRecordEnumState.Viewing -> transitionContentOfViewing(transitionIndex)
        }
    }


    // The content of `viewing`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfViewing(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfViewingAt0()
            1 -> transitionContentOfViewingAt1()
            2 -> transitionContentOfViewingAt2()
            3 -> transitionContentOfViewingAt3()
            4 -> transitionContentOfViewingAt4()
            5 -> transitionContentOfViewingAt5()
            6 -> transitionContentOfViewingAt6()
            7 -> transitionContentOfViewingAt7()
            8 -> transitionContentOfViewingAt8()
            9 -> transitionContentOfViewingAt9()
            10 -> transitionContentOfViewingAt10()
            11 -> transitionContentOfViewingAt11()
            12 -> transitionContentOfViewingAt12()
            13 -> transitionContentOfViewingAt13()
            else -> {}
        }
    }


    private fun transitionContentOfViewingAt0() {
                // SCE-MAP: static_record_enum.scxml:30 :: viewing :: _transition_0

            vShown = vShown.copy(layout = StaticRecordEnumViewModeEnum.WEEK)

            if (try { vFlips = com.sce.forge.runtime.SceChecked.add(vFlips, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfViewingAt1() {
                // SCE-MAP: static_record_enum.scxml:34 :: viewing :: _transition_1

            vShown = vShown.copy(layout = StaticRecordEnumViewModeEnum.MONTH)

            if (try { vFlips = com.sce.forge.runtime.SceChecked.add(vFlips, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfViewingAt2() {
                // SCE-MAP: static_record_enum.scxml:38 :: viewing :: _transition_2

            vShown = vShown.copy(layout = StaticRecordEnumViewModeEnum.AGENDA_LIST)
    }

    private fun transitionContentOfViewingAt3() {
                // SCE-MAP: static_record_enum.scxml:41 :: viewing :: _transition_3

            vShown = vShown.copy(layout = StaticRecordEnumViewModeEnum.MONTH)
    }

    private fun transitionContentOfViewingAt4() {
                // SCE-MAP: static_record_enum.scxml:44 :: viewing :: _transition_4

            if (try { vShown = vShown.copy(zoom = com.sce.forge.runtime.SceChecked.add(vShown.zoom, 1.toUByte())); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfViewingAt5() {
                // SCE-MAP: static_record_enum.scxml:48 :: viewing :: _transition_5

            if (if (vSeen.size < 4) { vSeen = vSeen + (vShown); false } else { true }) {
                return
            }
    }

    private fun transitionContentOfViewingAt6() {
                // SCE-MAP: static_record_enum.scxml:52 :: viewing :: _transition_6

            vWeeks = 0.toUInt()


            for (v in vSeen) {


            if (v.layout == StaticRecordEnumViewModeEnum.WEEK) {

            if (try { vWeeks = com.sce.forge.runtime.SceChecked.add(vWeeks, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
            }
            }
    }

    private fun transitionContentOfViewingAt7() {
                // SCE-MAP: static_record_enum.scxml:61 :: viewing :: _transition_7


            for (v in vSeen) {

            vShown = v
            }
    }

    private fun transitionContentOfViewingAt8() {
                // SCE-MAP: static_record_enum.scxml:71 :: viewing :: _transition_8

            if (try { vShown = vShown.copy(layout = com.sce.forge.runtime.SceChecked.at(vSeen, 0.toLong()).layout); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfViewingAt9() {
                // SCE-MAP: static_record_enum.scxml:74 :: viewing :: _transition_9

            if (try { vShown = vShown.copy(layout = com.sce.forge.runtime.SceChecked.at(vSeen, com.sce.forge.runtime.SceChecked.sub(vSeen.size.toUInt(), 1.toUInt()).toLong()).layout); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfViewingAt10() {
                // SCE-MAP: static_record_enum.scxml:77 :: viewing :: _transition_10

            if (try { vLeads = com.sce.forge.runtime.SceChecked.add(vLeads, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfViewingAt11() {
                // SCE-MAP: static_record_enum.scxml:84 :: viewing :: _transition_11

            if (try { vShown = com.sce.forge.runtime.SceChecked.at(vSeen, (0).toLong()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfViewingAt12() {
                // SCE-MAP: static_record_enum.scxml:87 :: viewing :: _transition_12

            if (try { vShown = com.sce.forge.runtime.SceChecked.at(vSeen, (com.sce.forge.runtime.SceChecked.sub(vSeen.size.toUInt(), 1.toUInt())).toLong()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfViewingAt13() {
                // SCE-MAP: static_record_enum.scxml:90 :: viewing :: _transition_13

            vSeen = emptyList()
    }
}
