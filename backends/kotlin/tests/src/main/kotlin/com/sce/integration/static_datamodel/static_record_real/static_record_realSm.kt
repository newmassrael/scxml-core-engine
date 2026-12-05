// SCE-GENERATED — DO NOT EDIT
// source-hash: c80a607aa4ca9499c2a60793c79121526422ae98182f2723283fcd0abdfc35ca
// source: static_record_real.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_record_real.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_record_real.scxml:15 :: _machine

package com.sce.integration.static_datamodel.static_record_real

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticRecordRealState : State {
    data object Idle : StaticRecordRealState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticRecordRealEvent : Event {
    data object Bump : StaticRecordRealEvent
    sealed interface Reading : StaticRecordRealEvent {
        data object Taken : Reading
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticRecordRealPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticRecordRealReadingTakenPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `reading.taken`. Consumers inject it via the `raiseReadingTaken` seam
// on the machine — they never name this class directly.
data class StaticRecordRealReadingTakenPayload(val sensor: UByte, val value: Double)


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: a `record:Reading` datamodel value. */
data class StaticRecordRealReadingRecord(val sensor: UByte, val value: Double) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("sensor" to SavedValues.of(sensor), "value" to SavedValues.of(value))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticRecordRealReadingRecord = StaticRecordRealReadingRecord(sensor = SavedValues.uint8(SavedValues.field(value, what, "sensor"), "$what.sensor"), value = SavedValues.float64(SavedValues.field(value, what, "value"), "$what.value"))
    }
}
// --- State Machine (W3C SCXML) ---

class StaticRecordRealStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticRecordRealState, StaticRecordRealEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `last` datamodel variable, published (`sce:direction="out"`). */
    private var vLast: StaticRecordRealReadingRecord = StaticRecordRealReadingRecord(sensor = 1.toUByte(), value = 0.5)

    /** What the published `last` holds. */
    val last: StaticRecordRealReadingRecord get() = vLast
    /** W3C SCXML 5.2: the `sum` datamodel variable, published (`sce:direction="out"`). */
    private var vSum: Double = 0.0

    /** What the published `sum` holds. */
    val sum: Double get() = vSum

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var sum: Double? = null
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
        vLast = StaticRecordRealReadingRecord(sensor = 1.toUByte(), value = 0.5)
        vSum = params.sum ?: (0.0)
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val last: StaticRecordRealReadingRecord,
        val sum: Double,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticRecordRealState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        last = vLast,
        sum = vSum,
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
        first = "0b5a0c00317d882447142f0a5b7a92abd2451fbaa917cdadf8c12dbd38a54544",
        revised = "5410e801c24fac06ec162b9be5465bd6c603297c1d4f2d19f883ffe2655d75e7",
        format2First = "0b5a0c00317d882447142f0a5b7a92abd2451fbaa917cdadf8c12dbd38a54544",
        format2Revised = "5410e801c24fac06ec162b9be5465bd6c603297c1d4f2d19f883ffe2655d75e7",
        records = listOf(
            RecordLineage(
                event = "reading.taken",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                widened = listOf(
                ),
                holders = listOf(
                    RecordHolder("last", false),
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
        variables += "last" to vLast.toSaved()
        variables += "sum" to SavedValues.of(vSum)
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
        vLast = StaticRecordRealReadingRecord.fromSaved(savedGrown.variable("last"), "last")
        vSum = SavedValues.float64(savedGrown.variable("sum"), "sum")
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
        StaticRecordRealReadingRecord.fromSaved(savedGrown.variable("last"), "last")
        SavedValues.float64(savedGrown.variable("sum"), "sum")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingReadingTakenPayload: StaticRecordRealReadingTakenPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticRecordRealEvent, metadata: EventMetadata) {
        pendingReadingTakenPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticRecordRealReadingTakenPayload -> pendingReadingTakenPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticRecordRealEvent.Reading.Taken) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingReadingTakenPayload = StaticRecordRealReadingTakenPayload(fields.uint8("sensor"), fields.float64("value"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `reading.taken` — binds the event name and the payload field values in one call.
    fun raiseReadingTaken(sensor: UByte, value: Double) {
        send(
            StaticRecordRealEvent.Reading.Taken,
            EventMetadata(
                type = "external",
                typedPayload = StaticRecordRealReadingTakenPayload(sensor, value),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("sensor" to sensor, "value" to value))
            )
        )
    }


    override val initialState: StaticRecordRealState = StaticRecordRealState.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticRecordRealState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticRecordRealState, HistoryId>> =
            listOf(StateTarget(StaticRecordRealState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticRecordRealState, HistoryId>(
            StaticRecordRealState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticRecordRealState, HistoryId>(
            StaticRecordRealState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticRecordRealState? = when (stateId) {
        "idle" -> StaticRecordRealState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticRecordRealState): String = when (state) {
        is StaticRecordRealState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticRecordRealState): Int = when (state) {
        is StaticRecordRealState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticRecordRealEvent? = when (name) {
        "bump" -> StaticRecordRealEvent.Bump
        "reading.taken" -> StaticRecordRealEvent.Reading.Taken
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticRecordRealEvent): String? = when (event) {
        is StaticRecordRealEvent.Bump -> "bump"
        is StaticRecordRealEvent.Reading.Taken -> "reading.taken"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticRecordRealState, event: StaticRecordRealEvent?): EnabledTransition<StaticRecordRealState, HistoryId>? = when (state) {
        is StaticRecordRealState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticRecordRealState, event: StaticRecordRealEvent?): EnabledTransition<StaticRecordRealState, HistoryId>? = when {
        event is StaticRecordRealEvent.Bump -> TransitionsPart0.transitionIdleAt0
        event is StaticRecordRealEvent.Reading.Taken -> TransitionsPart0.transitionIdleAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_record_real.scxml:15 :: _machine
    override fun onEntry(state: StaticRecordRealState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticRecordRealState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_record_real.scxml:25 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_record_real.scxml:15 :: _machine
    override fun onExit(state: StaticRecordRealState) {
        when (state) {
            is StaticRecordRealState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_record_real.scxml:25 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_record_real.scxml:15 :: _machine
    override fun executeTransitionContent(source: StaticRecordRealState, transitionIndex: Int) {
        when (source) {
            is StaticRecordRealState.Idle -> transitionContentOfIdle(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: static_record_real.scxml:26 :: idle :: _transition_0

            vLast = vLast.copy(value = vLast.value * 2.0 + 1.5)

            vSum = vSum + vLast.value
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_record_real.scxml:30 :: idle :: _transition_1
                if (pendingReadingTakenPayload == null) {
                    return
                }

            vLast = vLast.copy(sensor = pendingReadingTakenPayload!!.sensor)

            vLast = vLast.copy(value = pendingReadingTakenPayload!!.value)
    }
}
