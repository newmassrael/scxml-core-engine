// SCE-GENERATED — DO NOT EDIT
// source-hash: 862d2de6c0a55c5052b8187f8147b0c939fb9349048c4fa7af45b9fda90f8125
// source: static_payload_bytes.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_payload_bytes.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_payload_bytes.scxml:28 :: _machine

package com.sce.integration.static_datamodel.static_payload_bytes

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticPayloadBytesState : State {
    data object Idle : StaticPayloadBytesState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticPayloadBytesEvent : Event {
    sealed interface Error : StaticPayloadBytesEvent {
        data object Execution : Error
    }
    sealed interface Framed : StaticPayloadBytesEvent {
        data object Taken : Framed
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticPayloadBytesPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticPayloadBytesFramedTakenPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `framed.taken`. Consumers inject it via the `raiseFramedTaken` seam
// on the machine — they never name this class directly.
data class StaticPayloadBytesFramedTakenPayload(val sensor: UByte, val frame: ByteArray)


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: a `record:Framed` datamodel value. */
data class StaticPayloadBytesFramedRecord(val sensor: UByte, val frame: ByteArray) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("sensor" to SavedValues.of(sensor), "frame" to SavedValues.of(frame))

    override fun equals(other: Any?): Boolean =
        other is StaticPayloadBytesFramedRecord && sensor == other.sensor && frame.contentEquals(other.frame)

    override fun hashCode(): Int = 31 * (31 * (0) + sensor.hashCode()) + frame.contentHashCode()

    /** This value with a copy of each byte string, which a host may write into. */
    fun detached(): StaticPayloadBytesFramedRecord = copy(frame = frame.copyOf())

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticPayloadBytesFramedRecord = StaticPayloadBytesFramedRecord(sensor = SavedValues.uint8(SavedValues.field(value, what, "sensor"), "$what.sensor"), frame = SavedValues.bytes(SavedValues.field(value, what, "frame"), "$what.frame", 8))
    }
}
// --- State Machine (W3C SCXML) ---

class StaticPayloadBytesStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticPayloadBytesState, StaticPayloadBytesEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticPayloadBytesEvent> = setOf(
        StaticPayloadBytesEvent.Framed.Taken,
    )

    override fun tracesEventData(event: StaticPayloadBytesEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `last` datamodel variable, published (`sce:direction="out"`). */
    private var vLast: StaticPayloadBytesFramedRecord = StaticPayloadBytesFramedRecord(sensor = 1.toUByte(), frame = "ab".toByteArray())

    /** What the published `last` holds. */
    val last: StaticPayloadBytesFramedRecord get() = vLast.detached()
    /** W3C SCXML 5.2: the `held` datamodel variable, published (`sce:direction="out"`). */
    private var vHeld: ByteArray = "z".toByteArray()

    /** What the published `held` holds. */
    val held: ByteArray get() = vHeld.copyOf()
    /** W3C SCXML 5.2: the `frames` datamodel variable, published (`sce:direction="out"`). */
    private var vFrames: List<StaticPayloadBytesFramedRecord> = emptyList()

    /** What the published `frames` holds. */
    val frames: List<StaticPayloadBytesFramedRecord> get() = vFrames.map { it.detached() }
    /** W3C SCXML 5.2: the `size` datamodel variable, published (`sce:direction="out"`). */
    private var vSize: UInt = 0.toUInt()

    /** What the published `size` holds. */
    val size: UInt get() = vSize
    /** W3C SCXML 5.2: the `matches` datamodel variable, published (`sce:direction="out"`). */
    private var vMatches: UInt = 0.toUInt()

    /** What the published `matches` holds. */
    val matches: UInt get() = vMatches
    /** W3C SCXML 5.2: the `misses` datamodel variable, published (`sce:direction="out"`). */
    private var vMisses: UInt = 0.toUInt()

    /** What the published `misses` holds. */
    val misses: UInt get() = vMisses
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
        var size: UInt? = null
        var matches: UInt? = null
        var misses: UInt? = null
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
        vLast = StaticPayloadBytesFramedRecord(sensor = 1.toUByte(), frame = "ab".toByteArray())
        vHeld = "z".toByteArray()
        vFrames = emptyList()
        vSize = params.size ?: (0.toUInt())
        vMatches = params.matches ?: (0.toUInt())
        vMisses = params.misses ?: (0.toUInt())
        vErrors = params.errors ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val last: StaticPayloadBytesFramedRecord,
        val held: ByteArray,
        val frames: List<StaticPayloadBytesFramedRecord>,
        val size: UInt,
        val matches: UInt,
        val misses: UInt,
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
        val configuration: Set<StaticPayloadBytesState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        last = vLast.detached(),
        held = vHeld.copyOf(),
        frames = vFrames.map { it.detached() },
        size = vSize,
        matches = vMatches,
        misses = vMisses,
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
        first = "1d99c0231d4ab8a7c44c92f7adf331ab1bfc3c6129d0ab0293cbbc7394d4f46a",
        revised = "fe0a0f7e2b6e502d7e3540680d34108416e8900538fc98fe0767b11f788432be",
        format2First = "1d99c0231d4ab8a7c44c92f7adf331ab1bfc3c6129d0ab0293cbbc7394d4f46a",
        format2Revised = "fe0a0f7e2b6e502d7e3540680d34108416e8900538fc98fe0767b11f788432be",
        records = listOf(
            RecordLineage(
                event = "framed.taken",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                widened = listOf(
                ),
                holders = listOf(
                    RecordHolder("last", false),
                    RecordHolder("frames", true),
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
        variables += "held" to SavedValues.of(vHeld)
        variables += "frames" to SavedValues.list(vFrames) { it.toSaved() }
        variables += "size" to SavedValues.of(vSize)
        variables += "matches" to SavedValues.of(vMatches)
        variables += "misses" to SavedValues.of(vMisses)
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
        vLast = StaticPayloadBytesFramedRecord.fromSaved(savedGrown.variable("last"), "last")
        vHeld = SavedValues.bytes(savedGrown.variable("held"), "held", 4)
        vFrames = SavedValues.list(savedGrown.variable("frames"), "frames", 3) { e, w -> StaticPayloadBytesFramedRecord.fromSaved(e, w) }
        vSize = SavedValues.uint32(savedGrown.variable("size"), "size")
        vMatches = SavedValues.uint32(savedGrown.variable("matches"), "matches")
        vMisses = SavedValues.uint32(savedGrown.variable("misses"), "misses")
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
        StaticPayloadBytesFramedRecord.fromSaved(savedGrown.variable("last"), "last")
        SavedValues.bytes(savedGrown.variable("held"), "held", 4)
        SavedValues.list(savedGrown.variable("frames"), "frames", 3) { e, w -> StaticPayloadBytesFramedRecord.fromSaved(e, w) }
        SavedValues.uint32(savedGrown.variable("size"), "size")
        SavedValues.uint32(savedGrown.variable("matches"), "matches")
        SavedValues.uint32(savedGrown.variable("misses"), "misses")
        SavedValues.uint32(savedGrown.variable("errors"), "errors")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingFramedTakenPayload: StaticPayloadBytesFramedTakenPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticPayloadBytesEvent, metadata: EventMetadata) {
        pendingFramedTakenPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticPayloadBytesFramedTakenPayload -> pendingFramedTakenPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticPayloadBytesEvent.Framed.Taken) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingFramedTakenPayload = StaticPayloadBytesFramedTakenPayload(fields.uint8("sensor"), fields.bytes("frame", 8))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `framed.taken` — binds the event name and the payload field values in one call.
    fun raiseFramedTaken(sensor: UByte, frame: ByteArray) {
        send(
            StaticPayloadBytesEvent.Framed.Taken,
            EventMetadata(
                type = "external",
                typedPayload = StaticPayloadBytesFramedTakenPayload(sensor, frame),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("sensor" to sensor, "frame" to frame))
            )
        )
    }


    override val initialState: StaticPayloadBytesState = StaticPayloadBytesState.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticPayloadBytesState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticPayloadBytesState, HistoryId>> =
            listOf(StateTarget(StaticPayloadBytesState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticPayloadBytesState, HistoryId>(
            StaticPayloadBytesState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticPayloadBytesState, HistoryId>(
            StaticPayloadBytesState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticPayloadBytesState, HistoryId>(
            StaticPayloadBytesState.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticPayloadBytesState, HistoryId>(
            StaticPayloadBytesState.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 4, as the microstep reads it.
        val transitionIdleAt4 = EnabledTransition<StaticPayloadBytesState, HistoryId>(
            StaticPayloadBytesState.Idle,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 5, as the microstep reads it.
        val transitionIdleAt5 = EnabledTransition<StaticPayloadBytesState, HistoryId>(
            StaticPayloadBytesState.Idle,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 6, as the microstep reads it.
        val transitionIdleAt6 = EnabledTransition<StaticPayloadBytesState, HistoryId>(
            StaticPayloadBytesState.Idle,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 7, as the microstep reads it.
        val transitionIdleAt7 = EnabledTransition<StaticPayloadBytesState, HistoryId>(
            StaticPayloadBytesState.Idle,
            emptyList(),
            7,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticPayloadBytesState? = when (stateId) {
        "idle" -> StaticPayloadBytesState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticPayloadBytesState): String = when (state) {
        is StaticPayloadBytesState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticPayloadBytesState): Int = when (state) {
        is StaticPayloadBytesState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticPayloadBytesEvent? = when (name) {
        "error.execution" -> StaticPayloadBytesEvent.Error.Execution
        "framed.taken" -> StaticPayloadBytesEvent.Framed.Taken
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticPayloadBytesEvent): String? = when (event) {
        is StaticPayloadBytesEvent.Error.Execution -> "error.execution"
        is StaticPayloadBytesEvent.Framed.Taken -> "framed.taken"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticPayloadBytesState, event: StaticPayloadBytesEvent?): EnabledTransition<StaticPayloadBytesState, HistoryId>? = when (state) {
        is StaticPayloadBytesState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticPayloadBytesState, event: StaticPayloadBytesEvent?): EnabledTransition<StaticPayloadBytesState, HistoryId>? = when {
        event is StaticPayloadBytesEvent.Framed.Taken && pendingFramedTakenPayload != null && (pendingFramedTakenPayload!!.sensor == 0.toUByte() && pendingFramedTakenPayload!!.frame.contentEquals("ab".toByteArray())) -> TransitionsPart0.transitionIdleAt0
        event is StaticPayloadBytesEvent.Framed.Taken && pendingFramedTakenPayload != null && (pendingFramedTakenPayload!!.sensor == 0.toUByte()) -> TransitionsPart0.transitionIdleAt1
        event is StaticPayloadBytesEvent.Framed.Taken && pendingFramedTakenPayload != null && (pendingFramedTakenPayload!!.sensor >= 200.toUByte()) -> TransitionsPart0.transitionIdleAt2
        event is StaticPayloadBytesEvent.Framed.Taken && pendingFramedTakenPayload != null && (pendingFramedTakenPayload!!.sensor >= 100.toUByte()) -> TransitionsPart0.transitionIdleAt3
        event is StaticPayloadBytesEvent.Framed.Taken && pendingFramedTakenPayload != null && (pendingFramedTakenPayload!!.sensor >= 50.toUByte()) -> TransitionsPart0.transitionIdleAt4
        event is StaticPayloadBytesEvent.Framed.Taken && pendingFramedTakenPayload != null && (pendingFramedTakenPayload!!.sensor >= 40.toUByte()) -> TransitionsPart0.transitionIdleAt5
        event is StaticPayloadBytesEvent.Framed.Taken -> TransitionsPart0.transitionIdleAt6
        event is StaticPayloadBytesEvent.Error.Execution -> TransitionsPart0.transitionIdleAt7
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_payload_bytes.scxml:28 :: _machine
    override fun onEntry(state: StaticPayloadBytesState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticPayloadBytesState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_payload_bytes.scxml:43 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_payload_bytes.scxml:28 :: _machine
    override fun onExit(state: StaticPayloadBytesState) {
        when (state) {
            is StaticPayloadBytesState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_payload_bytes.scxml:43 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_payload_bytes.scxml:28 :: _machine
    override fun executeTransitionContent(source: StaticPayloadBytesState, transitionIndex: Int) {
        when (source) {
            is StaticPayloadBytesState.Idle -> transitionContentOfIdle(transitionIndex)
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
                // SCE-MAP: static_payload_bytes.scxml:44 :: idle :: _transition_0

            if (try { vMatches = com.sce.forge.runtime.SceChecked.add(vMatches, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticPayloadBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='matches'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_payload_bytes.scxml:47 :: idle :: _transition_1

            if (try { vMisses = com.sce.forge.runtime.SceChecked.add(vMisses, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticPayloadBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='misses'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_payload_bytes.scxml:50 :: idle :: _transition_2
                if (pendingFramedTakenPayload == null) {
                    return
                }

            if (try { vLast = StaticPayloadBytesFramedRecord(sensor = pendingFramedTakenPayload!!.sensor, frame = com.sce.forge.runtime.SceChecked.bounded(pendingFramedTakenPayload!!.frame, 8)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticPayloadBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='last'>: an integer operation overflowed or failed"); true }) {
                return
            }

            if (try { if (vFrames.size < 3) { vFrames = vFrames + (StaticPayloadBytesFramedRecord(sensor = pendingFramedTakenPayload!!.sensor, frame = com.sce.forge.runtime.SceChecked.bounded(pendingFramedTakenPayload!!.frame, 8))); false } else { raisePlatformError(StaticPayloadBytesEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='frames'>: the list already holds its capacity of 3"); true } } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticPayloadBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<sce:append target='frames'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_payload_bytes.scxml:54 :: idle :: _transition_3
                if (pendingFramedTakenPayload == null) {
                    return
                }

            if (try { vHeld = com.sce.forge.runtime.SceChecked.bounded(pendingFramedTakenPayload!!.frame, 4); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticPayloadBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='held'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vSize = pendingFramedTakenPayload!!.frame.size.toUInt()
    }

    private fun transitionContentOfIdleAt4() {
                // SCE-MAP: static_payload_bytes.scxml:62 :: idle :: _transition_4
                if (pendingFramedTakenPayload == null) {
                    return
                }

            vSize = pendingFramedTakenPayload!!.frame.size.toUInt()
    }

    private fun transitionContentOfIdleAt5() {
                // SCE-MAP: static_payload_bytes.scxml:68 :: idle :: _transition_5

            if (try { vMisses = com.sce.forge.runtime.SceChecked.add(vMisses, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticPayloadBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='misses'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt6() {
                // SCE-MAP: static_payload_bytes.scxml:71 :: idle :: _transition_6
                if (pendingFramedTakenPayload == null) {
                    return
                }

            if (try { vLast = vLast.copy(frame = com.sce.forge.runtime.SceChecked.bounded(pendingFramedTakenPayload!!.frame, 8)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticPayloadBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='last.frame'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vLast = vLast.copy(sensor = pendingFramedTakenPayload!!.sensor)
    }

    private fun transitionContentOfIdleAt7() {
                // SCE-MAP: static_payload_bytes.scxml:75 :: idle :: _transition_7

            if (try { vErrors = com.sce.forge.runtime.SceChecked.add(vErrors, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticPayloadBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='errors'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
