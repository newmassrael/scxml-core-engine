// SCE-GENERATED — DO NOT EDIT
// source-hash: 608999bc28c1702c4b0f87db00c4199b8e256650b3012d114833eff1df9fe934
// source: static_host_bytes.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_host_bytes.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_host_bytes.scxml:24 :: _machine

package com.sce.integration.static_datamodel.static_host_bytes

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticHostBytesState : State {
    data object Idle : StaticHostBytesState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticHostBytesEvent : Event {
    data object Choice : StaticHostBytesEvent
    data object Datum : StaticHostBytesEvent
    data object Field : StaticHostBytesEvent
    sealed interface Framed : StaticHostBytesEvent {
        data object Taken : Framed
    }
    data object Named : StaticHostBytesEvent
    data object NamedOr : StaticHostBytesEvent
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticHostBytesPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticHostBytesFramedTakenPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `framed.taken`. Consumers inject it via the `raiseFramedTaken` seam
// on the machine — they never name this class directly.
data class StaticHostBytesFramedTakenPayload(val sensor: UByte, val frame: ByteArray)


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: a `record:Framed` datamodel value. */
data class StaticHostBytesFramedRecord(val sensor: UByte, val frame: ByteArray) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("sensor" to SavedValues.of(sensor), "frame" to SavedValues.of(frame))

    override fun equals(other: Any?): Boolean =
        other is StaticHostBytesFramedRecord && sensor == other.sensor && frame.contentEquals(other.frame)

    override fun hashCode(): Int = 31 * (31 * (0) + sensor.hashCode()) + frame.contentHashCode()

    /** This value with a copy of each byte string, which a host may write into. */
    fun detached(): StaticHostBytesFramedRecord = copy(frame = frame.copyOf())

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticHostBytesFramedRecord = StaticHostBytesFramedRecord(sensor = SavedValues.uint8(SavedValues.field(value, what, "sensor"), "$what.sensor"), frame = SavedValues.bytes(SavedValues.field(value, what, "frame"), "$what.frame", 8))
    }
}
// --- State Machine (W3C SCXML) ---

// ── W3C SCXML G.7: `<sce:action>` host dispatch ───────────────────────
/**
 * W3C SCXML G.7: host operations dispatched by `<sce:action>`.
 * The host supplies the side effects while the statechart keeps each
 * operation symbolic. No runtime script engine is involved.
 */
interface StaticHostBytesActions {
    fun showLabel(label: String)
    fun txFrame(canId: UShort, frame: ByteArray)
}

/**
 * [StaticHostBytesActions] that performs nothing and records every call in order —
 * the host a test drives the machine with. Read [calls] after the machine
 * has run; each call is compared by value.
 */
class RecordingStaticHostBytesActions : StaticHostBytesActions {
    /** One recorded host call. */
    sealed interface Call {
        data class ShowLabel(val label: String) : Call
        data class TxFrame(val canId: UShort, val frame: List<Byte>) : Call
    }

    private val sceRecorded = mutableListOf<Call>()

    /** Every call so far, oldest first. */
    val calls: List<Call>
        get() = sceRecorded.toList()

    /** Forget the calls recorded so far. */
    fun clear() {
        sceRecorded.clear()
    }

    override fun showLabel(label: String) {
        sceRecorded += Call.ShowLabel(label)
    }
    override fun txFrame(canId: UShort, frame: ByteArray) {
        sceRecorded += Call.TxFrame(canId, frame.toList())
    }
}


/**
 * The host a machine whose trace port is on calls in place of its own
 * (docs/adr/0156, D17): each act is told to the step that makes it, by its
 * name with its arguments in the saved form, and handed on to the host; a
 * child's host and an input, which are no acts, are handed on untold.
 */
private class TracedStaticHostBytesActions(
    val sceHost: StaticHostBytesActions,
    private val sceTell: (String, String?) -> Unit,
) : StaticHostBytesActions {

    override fun showLabel(label: String) {
        val sceArguments = LinkedHashMap<String, Any?>()
        sceArguments["label"] = SavedValues.of(label)
        sceTell("showLabel", Json.write(sceArguments))
        sceHost.showLabel(label)
    }

    override fun txFrame(canId: UShort, frame: ByteArray) {
        val sceArguments = LinkedHashMap<String, Any?>()
        sceArguments["canId"] = SavedValues.of(canId)
        sceArguments["frame"] = SavedValues.of(frame)
        sceTell("txFrame", Json.write(sceArguments))
        sceHost.txFrame(canId, frame)
    }

    companion object {
        /**
         * The host a machine calls from now on: one that tells [tell] each act
         * and hands it on to [actions], or, for [tell] `null`, the host
         * [actions] stands in for (docs/adr/0156, D17).
         */
        fun told(actions: StaticHostBytesActions, tell: ((String, String?) -> Unit)?): StaticHostBytesActions {
            val host = if (actions is TracedStaticHostBytesActions) actions.sceHost else actions
            return if (tell == null) host else TracedStaticHostBytesActions(host, tell)
        }
    }
}

class StaticHostBytesStateMachine(
    /**
     * W3C SCXML G.7: the host implementation every `<sce:action>` in this
     * document calls directly (`actions.<op>(…)`) instead of the script
     * engine.
     *
     * A constructor parameter rather than a setter, because the initial
     * state's `<onentry>` can already perform an act — a host installed
     * afterwards would arrive one act too late. It leads the parameter list
     * so it stays in the same position whether or not this machine also
     * takes a script engine.
     */
    actions: StaticHostBytesActions,
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticHostBytesState, StaticHostBytesEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    /**
     * The host every act is handed to: the one this machine was built with, or,
     * while a trace port is set, one that tells each act to the step that makes
     * it and hands it on (docs/adr/0156, D17).
     */
    private var actions: StaticHostBytesActions = actions

    override fun tellTraceCalls(tell: ((String, String?) -> Unit)?) {
        actions = TracedStaticHostBytesActions.told(actions, tell)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticHostBytesEvent> = setOf(
        StaticHostBytesEvent.Framed.Taken,
    )

    override fun tracesEventData(event: StaticHostBytesEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `canId` datamodel variable, the machine's own. */
    private var vCanId: UShort = 7.toUShort()
    /** W3C SCXML 5.2: the `outgoing` datamodel variable, the machine's own. */
    private var vOutgoing: ByteArray = "ab".toByteArray()
    /** W3C SCXML 5.2: the `last` datamodel variable, the machine's own. */
    private var vLast: StaticHostBytesFramedRecord = StaticHostBytesFramedRecord(sensor = 1.toUByte(), frame = "cd".toByteArray())
    /** W3C SCXML 5.2: the `label` datamodel variable, the machine's own. */
    private var vLabel: String = "tag"
    /** W3C SCXML 5.2: the `useLast` datamodel variable, the machine's own. */
    private var vUseLast: Boolean = false

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var canId: UShort? = null
        var label: String? = null
        var useLast: Boolean? = null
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
        vCanId = params.canId ?: (7.toUShort())
        vOutgoing = "ab".toByteArray()
        vLast = StaticHostBytesFramedRecord(sensor = 1.toUByte(), frame = "cd".toByteArray())
        vLabel = params.label ?: ("tag")
        vUseLast = params.useLast ?: (false)
    }

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticHostBytesState>,
        val truncated: Boolean,
    )

    private val _snapshot = kotlinx.coroutines.flow.MutableStateFlow(
        Snapshot(emptySet(), false)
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
        _snapshot.value = Snapshot(activeConfiguration, truncated)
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
        first = "a78b10d7d724290091cfd4249b7cbd71c5d1652095a42c8e779be797c8d83e1e",
        revised = "8fa1baa5eeddb42fc5501b9a114fa9267b936c1b0ec65cf78a03876d480aff19",
        format2First = "a78b10d7d724290091cfd4249b7cbd71c5d1652095a42c8e779be797c8d83e1e",
        format2Revised = "8fa1baa5eeddb42fc5501b9a114fa9267b936c1b0ec65cf78a03876d480aff19",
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
        variables += "canId" to SavedValues.of(vCanId)
        variables += "outgoing" to SavedValues.of(vOutgoing)
        variables += "last" to vLast.toSaved()
        variables += "label" to SavedValues.of(vLabel)
        variables += "useLast" to SavedValues.of(vUseLast)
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
        vCanId = SavedValues.uint16(savedGrown.variable("canId"), "canId")
        vOutgoing = SavedValues.bytes(savedGrown.variable("outgoing"), "outgoing", 8)
        vLast = StaticHostBytesFramedRecord.fromSaved(savedGrown.variable("last"), "last")
        vLabel = SavedValues.string(savedGrown.variable("label"), "label", 8)
        vUseLast = SavedValues.bool(savedGrown.variable("useLast"), "useLast")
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
        SavedValues.uint16(savedGrown.variable("canId"), "canId")
        SavedValues.bytes(savedGrown.variable("outgoing"), "outgoing", 8)
        StaticHostBytesFramedRecord.fromSaved(savedGrown.variable("last"), "last")
        SavedValues.string(savedGrown.variable("label"), "label", 8)
        SavedValues.bool(savedGrown.variable("useLast"), "useLast")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingFramedTakenPayload: StaticHostBytesFramedTakenPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticHostBytesEvent, metadata: EventMetadata) {
        pendingFramedTakenPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticHostBytesFramedTakenPayload -> pendingFramedTakenPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticHostBytesEvent.Framed.Taken) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingFramedTakenPayload = StaticHostBytesFramedTakenPayload(fields.uint8("sensor"), fields.bytes("frame", 8))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `framed.taken` — binds the event name and the payload field values in one call.
    fun raiseFramedTaken(sensor: UByte, frame: ByteArray) {
        send(
            StaticHostBytesEvent.Framed.Taken,
            EventMetadata(
                type = "external",
                typedPayload = StaticHostBytesFramedTakenPayload(sensor, frame),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("sensor" to sensor, "frame" to frame))
            )
        )
    }


    override val initialState: StaticHostBytesState = StaticHostBytesState.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticHostBytesState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticHostBytesState, HistoryId>> =
            listOf(StateTarget(StaticHostBytesState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticHostBytesState, HistoryId>(
            StaticHostBytesState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticHostBytesState, HistoryId>(
            StaticHostBytesState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticHostBytesState, HistoryId>(
            StaticHostBytesState.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticHostBytesState, HistoryId>(
            StaticHostBytesState.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 4, as the microstep reads it.
        val transitionIdleAt4 = EnabledTransition<StaticHostBytesState, HistoryId>(
            StaticHostBytesState.Idle,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 5, as the microstep reads it.
        val transitionIdleAt5 = EnabledTransition<StaticHostBytesState, HistoryId>(
            StaticHostBytesState.Idle,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticHostBytesState? = when (stateId) {
        "idle" -> StaticHostBytesState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticHostBytesState): String = when (state) {
        is StaticHostBytesState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticHostBytesState): Int = when (state) {
        is StaticHostBytesState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticHostBytesEvent? = when (name) {
        "choice" -> StaticHostBytesEvent.Choice
        "datum" -> StaticHostBytesEvent.Datum
        "field" -> StaticHostBytesEvent.Field
        "framed.taken" -> StaticHostBytesEvent.Framed.Taken
        "named" -> StaticHostBytesEvent.Named
        "named_or" -> StaticHostBytesEvent.NamedOr
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticHostBytesEvent): String? = when (event) {
        is StaticHostBytesEvent.Choice -> "choice"
        is StaticHostBytesEvent.Datum -> "datum"
        is StaticHostBytesEvent.Field -> "field"
        is StaticHostBytesEvent.Framed.Taken -> "framed.taken"
        is StaticHostBytesEvent.Named -> "named"
        is StaticHostBytesEvent.NamedOr -> "named_or"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticHostBytesState, event: StaticHostBytesEvent?): EnabledTransition<StaticHostBytesState, HistoryId>? = when (state) {
        is StaticHostBytesState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticHostBytesState, event: StaticHostBytesEvent?): EnabledTransition<StaticHostBytesState, HistoryId>? = when {
        event is StaticHostBytesEvent.Datum -> TransitionsPart0.transitionIdleAt0
        event is StaticHostBytesEvent.Field -> TransitionsPart0.transitionIdleAt1
        event is StaticHostBytesEvent.Choice -> TransitionsPart0.transitionIdleAt2
        event is StaticHostBytesEvent.Framed.Taken -> TransitionsPart0.transitionIdleAt3
        event is StaticHostBytesEvent.Named -> TransitionsPart0.transitionIdleAt4
        event is StaticHostBytesEvent.NamedOr -> TransitionsPart0.transitionIdleAt5
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_host_bytes.scxml:24 :: _machine
    override fun onEntry(state: StaticHostBytesState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticHostBytesState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_host_bytes.scxml:37 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_host_bytes.scxml:24 :: _machine
    override fun onExit(state: StaticHostBytesState) {
        when (state) {
            is StaticHostBytesState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_host_bytes.scxml:37 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_host_bytes.scxml:24 :: _machine
    override fun executeTransitionContent(source: StaticHostBytesState, transitionIndex: Int) {
        when (source) {
            is StaticHostBytesState.Idle -> transitionContentOfIdle(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: static_host_bytes.scxml:38 :: idle :: _transition_0

            // W3C SCXML G.7: <sce:action name="txFrame">
            actions.txFrame(vCanId, vOutgoing)
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_host_bytes.scxml:44 :: idle :: _transition_1

            // W3C SCXML G.7: <sce:action name="txFrame">
            actions.txFrame(vCanId, vLast.frame)
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_host_bytes.scxml:50 :: idle :: _transition_2

            vUseLast = true

            // W3C SCXML G.7: <sce:action name="txFrame">
            actions.txFrame(vCanId, if (vUseLast) vLast.frame else vOutgoing)
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_host_bytes.scxml:57 :: idle :: _transition_3

            // W3C SCXML G.7: <sce:action name="txFrame">
            if ((pendingFramedTakenPayload?.let { actions.txFrame(vCanId, pendingFramedTakenPayload!!.frame); false } ?: run { true })) {
                return
            }
    }

    private fun transitionContentOfIdleAt4() {
                // SCE-MAP: static_host_bytes.scxml:63 :: idle :: _transition_4

            // W3C SCXML G.7: <sce:action name="showLabel">
            actions.showLabel(vLabel)
    }

    private fun transitionContentOfIdleAt5() {
                // SCE-MAP: static_host_bytes.scxml:68 :: idle :: _transition_5

            // W3C SCXML G.7: <sce:action name="showLabel">
            actions.showLabel(if (vUseLast) vLabel else "none")
    }
}
