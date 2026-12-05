// SCE-GENERATED — DO NOT EDIT
// source-hash: 0dcbef3f2565dbec36e8645c696c7fcd3a6512aeed9f56bfdb9880025c6a9256
// source: static_record_list.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_record_list.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_record_list.scxml:16 :: _machine

package com.sce.integration.static_datamodel.static_record_list

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticRecordListState : State {
    data object Collecting : StaticRecordListState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticRecordListEvent : Event {
    data object Clear : StaticRecordListEvent
    data object Copy : StaticRecordListEvent
    sealed interface Day : StaticRecordListEvent {
        data object Picked : Day
    }
    sealed interface Error : StaticRecordListEvent {
        data object Execution : Error
    }
    data object Latest : StaticRecordListEvent
    data object Reuse : StaticRecordListEvent
    data object Sum : StaticRecordListEvent
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticRecordListPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticRecordListDayPickedPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `day.picked`. Consumers inject it via the `raiseDayPicked` seam
// on the machine — they never name this class directly.
data class StaticRecordListDayPickedPayload(val year: UShort, val month: UByte, val dayOfMonth: UByte)


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: a `record:Day` datamodel value. */
data class StaticRecordListDayRecord(val year: UShort, val month: UByte, val dayOfMonth: UByte) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("year" to SavedValues.of(year), "month" to SavedValues.of(month), "dayOfMonth" to SavedValues.of(dayOfMonth))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticRecordListDayRecord = StaticRecordListDayRecord(year = SavedValues.uint16(SavedValues.field(value, what, "year"), "$what.year"), month = SavedValues.uint8(SavedValues.field(value, what, "month"), "$what.month"), dayOfMonth = SavedValues.uint8(SavedValues.field(value, what, "dayOfMonth"), "$what.dayOfMonth"))
    }
}
// --- State Machine (W3C SCXML) ---

class StaticRecordListStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticRecordListState, StaticRecordListEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticRecordListEvent> = setOf(
        StaticRecordListEvent.Day.Picked,
    )

    override fun tracesEventData(event: StaticRecordListEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `draft` datamodel variable, published (`sce:direction="out"`). */
    private var vDraft: StaticRecordListDayRecord = StaticRecordListDayRecord(year = 2026.toUShort(), month = 1.toUByte(), dayOfMonth = 1.toUByte())

    /** What the published `draft` holds. */
    val draft: StaticRecordListDayRecord get() = vDraft
    /** W3C SCXML 5.2: the `last` datamodel variable, published (`sce:direction="out"`). */
    private var vLast: StaticRecordListDayRecord = StaticRecordListDayRecord(year = 2000.toUShort(), month = 1.toUByte(), dayOfMonth = 1.toUByte())

    /** What the published `last` holds. */
    val last: StaticRecordListDayRecord get() = vLast
    /** W3C SCXML 5.2: the `days` datamodel variable, published (`sce:direction="out"`). */
    private var vDays: List<StaticRecordListDayRecord> = emptyList()

    /** What the published `days` holds. */
    val days: List<StaticRecordListDayRecord> get() = vDays
    /** W3C SCXML 5.2: the `copies` datamodel variable, published (`sce:direction="out"`). */
    private var vCopies: List<StaticRecordListDayRecord> = emptyList()

    /** What the published `copies` holds. */
    val copies: List<StaticRecordListDayRecord> get() = vCopies
    /** W3C SCXML 5.2: the `total` datamodel variable, published (`sce:direction="out"`). */
    private var vTotal: UInt = 0.toUInt()

    /** What the published `total` holds. */
    val total: UInt get() = vTotal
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
        vDraft = StaticRecordListDayRecord(year = 2026.toUShort(), month = 1.toUByte(), dayOfMonth = 1.toUByte())
        vLast = StaticRecordListDayRecord(year = 2000.toUShort(), month = 1.toUByte(), dayOfMonth = 1.toUByte())
        vDays = emptyList()
        vCopies = emptyList()
        vTotal = params.total ?: (0.toUInt())
        vErrors = params.errors ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val draft: StaticRecordListDayRecord,
        val last: StaticRecordListDayRecord,
        val days: List<StaticRecordListDayRecord>,
        val copies: List<StaticRecordListDayRecord>,
        val total: UInt,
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
        val configuration: Set<StaticRecordListState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        draft = vDraft,
        last = vLast,
        days = vDays,
        copies = vCopies,
        total = vTotal,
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
        first = "e6e67decba7328a76e16c522269b667c9df51c2beab7540118fb8a22a0ce7f0b",
        revised = "afe024a9eb8d535a9f2b9d73afbed9506d1090ad1174fcc2e106fa6eb2ca4a66",
        format2First = "e6e67decba7328a76e16c522269b667c9df51c2beab7540118fb8a22a0ce7f0b",
        format2Revised = "afe024a9eb8d535a9f2b9d73afbed9506d1090ad1174fcc2e106fa6eb2ca4a66",
        records = listOf(
            RecordLineage(
                event = "day.picked",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                widened = listOf(
                ),
                holders = listOf(
                    RecordHolder("draft", false),
                    RecordHolder("last", false),
                    RecordHolder("days", true),
                    RecordHolder("copies", true),
                ),
            ),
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
        variables += "draft" to vDraft.toSaved()
        variables += "last" to vLast.toSaved()
        variables += "days" to SavedValues.list(vDays) { it.toSaved() }
        variables += "copies" to SavedValues.list(vCopies) { it.toSaved() }
        variables += "total" to SavedValues.of(vTotal)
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
        vDraft = StaticRecordListDayRecord.fromSaved(savedGrown.variable("draft"), "draft")
        vLast = StaticRecordListDayRecord.fromSaved(savedGrown.variable("last"), "last")
        vDays = SavedValues.list(savedGrown.variable("days"), "days", 3) { e, w -> StaticRecordListDayRecord.fromSaved(e, w) }
        vCopies = SavedValues.list(savedGrown.variable("copies"), "copies", 3) { e, w -> StaticRecordListDayRecord.fromSaved(e, w) }
        vTotal = SavedValues.uint32(savedGrown.variable("total"), "total")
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
        StaticRecordListDayRecord.fromSaved(savedGrown.variable("draft"), "draft")
        StaticRecordListDayRecord.fromSaved(savedGrown.variable("last"), "last")
        SavedValues.list(savedGrown.variable("days"), "days", 3) { e, w -> StaticRecordListDayRecord.fromSaved(e, w) }
        SavedValues.list(savedGrown.variable("copies"), "copies", 3) { e, w -> StaticRecordListDayRecord.fromSaved(e, w) }
        SavedValues.uint32(savedGrown.variable("total"), "total")
        SavedValues.uint32(savedGrown.variable("errors"), "errors")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingDayPickedPayload: StaticRecordListDayPickedPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticRecordListEvent, metadata: EventMetadata) {
        pendingDayPickedPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticRecordListDayPickedPayload -> pendingDayPickedPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticRecordListEvent.Day.Picked) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingDayPickedPayload = StaticRecordListDayPickedPayload(fields.uint16("year"), fields.uint8("month"), fields.uint8("dayOfMonth"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `day.picked` — binds the event name and the payload field values in one call.
    fun raiseDayPicked(year: UShort, month: UByte, dayOfMonth: UByte) {
        send(
            StaticRecordListEvent.Day.Picked,
            EventMetadata(
                type = "external",
                typedPayload = StaticRecordListDayPickedPayload(year, month, dayOfMonth),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("year" to year, "month" to month, "dayOfMonth" to dayOfMonth))
            )
        )
    }


    override val initialState: StaticRecordListState = StaticRecordListState.Collecting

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
    override val documentInitialTargets: List<EntryTarget<StaticRecordListState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticRecordListState, HistoryId>> =
            listOf(StateTarget(StaticRecordListState.Collecting))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: collecting's transition 0, as the microstep reads it.
        val transitionCollectingAt0 = EnabledTransition<StaticRecordListState, HistoryId>(
            StaticRecordListState.Collecting,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: collecting's transition 1, as the microstep reads it.
        val transitionCollectingAt1 = EnabledTransition<StaticRecordListState, HistoryId>(
            StaticRecordListState.Collecting,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: collecting's transition 2, as the microstep reads it.
        val transitionCollectingAt2 = EnabledTransition<StaticRecordListState, HistoryId>(
            StaticRecordListState.Collecting,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: collecting's transition 3, as the microstep reads it.
        val transitionCollectingAt3 = EnabledTransition<StaticRecordListState, HistoryId>(
            StaticRecordListState.Collecting,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: collecting's transition 4, as the microstep reads it.
        val transitionCollectingAt4 = EnabledTransition<StaticRecordListState, HistoryId>(
            StaticRecordListState.Collecting,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: collecting's transition 5, as the microstep reads it.
        val transitionCollectingAt5 = EnabledTransition<StaticRecordListState, HistoryId>(
            StaticRecordListState.Collecting,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: collecting's transition 6, as the microstep reads it.
        val transitionCollectingAt6 = EnabledTransition<StaticRecordListState, HistoryId>(
            StaticRecordListState.Collecting,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticRecordListState? = when (stateId) {
        "collecting" -> StaticRecordListState.Collecting
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticRecordListState): String = when (state) {
        is StaticRecordListState.Collecting -> "collecting"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticRecordListState): Int = when (state) {
        is StaticRecordListState.Collecting -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticRecordListEvent? = when (name) {
        "clear" -> StaticRecordListEvent.Clear
        "copy" -> StaticRecordListEvent.Copy
        "day.picked" -> StaticRecordListEvent.Day.Picked
        "error.execution" -> StaticRecordListEvent.Error.Execution
        "latest" -> StaticRecordListEvent.Latest
        "reuse" -> StaticRecordListEvent.Reuse
        "sum" -> StaticRecordListEvent.Sum
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticRecordListEvent): String? = when (event) {
        is StaticRecordListEvent.Clear -> "clear"
        is StaticRecordListEvent.Copy -> "copy"
        is StaticRecordListEvent.Day.Picked -> "day.picked"
        is StaticRecordListEvent.Error.Execution -> "error.execution"
        is StaticRecordListEvent.Latest -> "latest"
        is StaticRecordListEvent.Reuse -> "reuse"
        is StaticRecordListEvent.Sum -> "sum"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticRecordListState, event: StaticRecordListEvent?): EnabledTransition<StaticRecordListState, HistoryId>? = when (state) {
        is StaticRecordListState.Collecting -> firstEnabledTransitionOfCollecting(state, event)
    }


    // collecting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfCollecting(state: StaticRecordListState, event: StaticRecordListEvent?): EnabledTransition<StaticRecordListState, HistoryId>? = when {
        event is StaticRecordListEvent.Day.Picked -> TransitionsPart0.transitionCollectingAt0
        event is StaticRecordListEvent.Sum -> TransitionsPart0.transitionCollectingAt1
        event is StaticRecordListEvent.Copy -> TransitionsPart0.transitionCollectingAt2
        event is StaticRecordListEvent.Latest -> TransitionsPart0.transitionCollectingAt3
        event is StaticRecordListEvent.Reuse -> TransitionsPart0.transitionCollectingAt4
        event is StaticRecordListEvent.Clear -> TransitionsPart0.transitionCollectingAt5
        event is StaticRecordListEvent.Error.Execution -> TransitionsPart0.transitionCollectingAt6
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_record_list.scxml:16 :: _machine
    override fun onEntry(state: StaticRecordListState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticRecordListState.Collecting -> onEntryOfCollecting()
        }
    }


    private fun onEntryOfCollecting() {
                // SCE-MAP: static_record_list.scxml:35 :: collecting :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_record_list.scxml:16 :: _machine
    override fun onExit(state: StaticRecordListState) {
        when (state) {
            is StaticRecordListState.Collecting -> onExitOfCollecting()
        }
    }


    private fun onExitOfCollecting() {
                // SCE-MAP: static_record_list.scxml:35 :: collecting :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_record_list.scxml:16 :: _machine
    override fun executeTransitionContent(source: StaticRecordListState, transitionIndex: Int) {
        when (source) {
            is StaticRecordListState.Collecting -> transitionContentOfCollecting(transitionIndex)
        }
    }


    // The content of `collecting`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfCollecting(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfCollectingAt0()
            1 -> transitionContentOfCollectingAt1()
            2 -> transitionContentOfCollectingAt2()
            3 -> transitionContentOfCollectingAt3()
            4 -> transitionContentOfCollectingAt4()
            5 -> transitionContentOfCollectingAt5()
            6 -> transitionContentOfCollectingAt6()
            else -> {}
        }
    }


    private fun transitionContentOfCollectingAt0() {
                // SCE-MAP: static_record_list.scxml:38 :: collecting :: _transition_0
                if (pendingDayPickedPayload == null) {
                    return
                }

            vDraft = vDraft.copy(year = pendingDayPickedPayload!!.year)

            vDraft = vDraft.copy(month = pendingDayPickedPayload!!.month)

            vDraft = vDraft.copy(dayOfMonth = pendingDayPickedPayload!!.dayOfMonth)

            if (if (vDays.size < 3) { vDays = vDays + (vDraft); false } else { raisePlatformError(StaticRecordListEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='days'>: the list already holds its capacity of 3"); true }) {
                return
            }
    }

    private fun transitionContentOfCollectingAt1() {
                // SCE-MAP: static_record_list.scxml:45 :: collecting :: _transition_1

            vTotal = 0.toUInt()


            for (d in vDays) {

            if (try { vTotal = com.sce.forge.runtime.SceChecked.add(vTotal, d.dayOfMonth.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordListEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='total'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }
    }

    private fun transitionContentOfCollectingAt2() {
                // SCE-MAP: static_record_list.scxml:52 :: collecting :: _transition_2

            vCopies = emptyList()


            for ((sce_position_of_i, d) in vDays.withIndex()) {
                @Suppress("UNUSED_VARIABLE") val i = sce_position_of_i.toUInt()

            if (if (vCopies.size < 3) { vCopies = vCopies + (d); false } else { raisePlatformError(StaticRecordListEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='copies'>: the list already holds its capacity of 3"); true }) {
                return
            }
            }
    }

    private fun transitionContentOfCollectingAt3() {
                // SCE-MAP: static_record_list.scxml:60 :: collecting :: _transition_3


            for (d in vDays) {

            vLast = d
            }
    }

    private fun transitionContentOfCollectingAt4() {
                // SCE-MAP: static_record_list.scxml:66 :: collecting :: _transition_4

            vDraft = vLast
    }

    private fun transitionContentOfCollectingAt5() {
                // SCE-MAP: static_record_list.scxml:69 :: collecting :: _transition_5

            vDays = emptyList()
    }

    private fun transitionContentOfCollectingAt6() {
                // SCE-MAP: static_record_list.scxml:72 :: collecting :: _transition_6

            if (try { vErrors = com.sce.forge.runtime.SceChecked.add(vErrors, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordListEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='errors'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
