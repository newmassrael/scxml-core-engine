// SCE-GENERATED — DO NOT EDIT
// source-hash: 0e89905ab9a738830249c0a57e0fe80367826df0b73c54f1a2d347470b19660d
// source: static_payload_enum_unimported.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_payload_enum_unimported.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_payload_enum_unimported.scxml:18 :: _machine

package com.sce.integration.static_datamodel.static_payload_enum_unimported

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticPayloadEnumUnimportedState : State {
    data object Listening : StaticPayloadEnumUnimportedState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticPayloadEnumUnimportedEvent : Event {
    sealed interface RecordList : StaticPayloadEnumUnimportedEvent {
        data object Refused : RecordList
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticPayloadEnumUnimportedPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticPayloadEnumUnimportedRecordListRefusedPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.refused`. Consumers inject it via the `raiseRecordListRefused` seam
// on the machine — they never name this class directly.
data class StaticPayloadEnumUnimportedRecordListRefusedPayload(val id: UInt, val field: UShort, val kind: StaticPayloadEnumUnimportedRecordCommandEnum, val reason: StaticPayloadEnumUnimportedWhyEnum, val command: ULong, val withdrawn: Boolean)


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: an `enum:Why` datamodel value. */
enum class StaticPayloadEnumUnimportedWhyEnum(val declaredName: String) {
    NOT_WRITER("notWriter"),
    NO_ROOM_FOR_VALUE("noRoomForValue"),
    NO_ROOM_FOR_HISTORY("noRoomForHistory"),
    NO_ROOM_FOR_DIGEST("noRoomForDigest"),
    CHANGE_TOO_LARGE("changeTooLarge"),
    REGISTER_NAMED_TWICE("registerNamedTwice"),
    CLOCK_EXHAUSTED("clockExhausted"),
    PEER_REFUSED("peerRefused");

    /** This value as a saved state writes it. */
    fun toSaved(): Any = declaredName

    /** The number the enum document declares for this value. */
    fun toUnderlying(): UByte = when (this) {
        NOT_WRITER -> 1u.toUByte()
        NO_ROOM_FOR_VALUE -> 2u.toUByte()
        NO_ROOM_FOR_HISTORY -> 3u.toUByte()
        NO_ROOM_FOR_DIGEST -> 4u.toUByte()
        CHANGE_TOO_LARGE -> 6u.toUByte()
        REGISTER_NAMED_TWICE -> 7u.toUByte()
        CLOCK_EXHAUSTED -> 8u.toUByte()
        PEER_REFUSED -> 9u.toUByte()
    }

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticPayloadEnumUnimportedWhyEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of Why")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): StaticPayloadEnumUnimportedWhyEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
/** SCE Accepted Subset §2.15: an `enum:record_command` datamodel value. */
enum class StaticPayloadEnumUnimportedRecordCommandEnum(val declaredName: String) {
    EDIT("edit"),
    CLEAR("clear"),
    RETIRE("retire");

    /** This value as a saved state writes it. */
    fun toSaved(): Any = declaredName

    /** The number the enum document declares for this value. */
    fun toUnderlying(): UByte = when (this) {
        EDIT -> 0u.toUByte()
        CLEAR -> 1u.toUByte()
        RETIRE -> 2u.toUByte()
    }

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticPayloadEnumUnimportedRecordCommandEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of record_command")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): StaticPayloadEnumUnimportedRecordCommandEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
/** SCE Accepted Subset §2.15: a `record:Refused` datamodel value. */
data class StaticPayloadEnumUnimportedRefusedRecord(val id: UInt, val field: UShort, val kind: StaticPayloadEnumUnimportedRecordCommandEnum, val reason: StaticPayloadEnumUnimportedWhyEnum, val command: ULong, val withdrawn: Boolean) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("id" to SavedValues.of(id), "field" to SavedValues.of(field), "kind" to kind.toSaved(), "reason" to reason.toSaved(), "command" to SavedValues.of(command), "withdrawn" to SavedValues.of(withdrawn))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticPayloadEnumUnimportedRefusedRecord = StaticPayloadEnumUnimportedRefusedRecord(id = SavedValues.uint32(SavedValues.field(value, what, "id"), "$what.id"), field = SavedValues.uint16(SavedValues.field(value, what, "field"), "$what.field"), kind = StaticPayloadEnumUnimportedRecordCommandEnum.fromSaved(SavedValues.field(value, what, "kind"), "$what.kind"), reason = StaticPayloadEnumUnimportedWhyEnum.fromSaved(SavedValues.field(value, what, "reason"), "$what.reason"), command = SavedValues.uint64(SavedValues.field(value, what, "command"), "$what.command"), withdrawn = SavedValues.bool(SavedValues.field(value, what, "withdrawn"), "$what.withdrawn"))
    }
}
// --- State Machine (W3C SCXML) ---

class StaticPayloadEnumUnimportedStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticPayloadEnumUnimportedState, StaticPayloadEnumUnimportedEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticPayloadEnumUnimportedEvent> = setOf(
        StaticPayloadEnumUnimportedEvent.RecordList.Refused,
    )

    override fun tracesEventData(event: StaticPayloadEnumUnimportedEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `last` datamodel variable, published (`sce:direction="out"`). */
    private var vLast: StaticPayloadEnumUnimportedWhyEnum? = null

    /** What the published `last` holds. */
    val last: StaticPayloadEnumUnimportedWhyEnum? get() = vLast
    /** W3C SCXML 5.2: the `kept` datamodel variable, published (`sce:direction="out"`). */
    private var vKept: List<StaticPayloadEnumUnimportedRefusedRecord> = emptyList()

    /** What the published `kept` holds. */
    val kept: List<StaticPayloadEnumUnimportedRefusedRecord> get() = vKept
    /** W3C SCXML 5.2: the `row` datamodel variable, published (`sce:direction="out"`). */
    private var vRow: UInt = 0.toUInt()

    /** What the published `row` holds. */
    val row: UInt get() = vRow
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
        var row: UInt? = null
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
        vLast = null
        vKept = emptyList()
        vRow = params.row ?: (0.toUInt())
        vRefusals = params.refusals ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val last: StaticPayloadEnumUnimportedWhyEnum?,
        val kept: List<StaticPayloadEnumUnimportedRefusedRecord>,
        val row: UInt,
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
        val configuration: Set<StaticPayloadEnumUnimportedState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        last = vLast,
        kept = vKept,
        row = vRow,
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
        first = "e6e710c3ee5576e7e59b057043abc9705709080a5d6e7853feb927052dd5aa2f",
        revised = "2eb56b96e592c1915bf2275169ed4dce44aa7f9b45a8734b0fc33514f13ba0ae",
        format2First = "86d1575a4d0b03a30cf0d461c3b32f1e1d79f8134d1688c0c727c6fb7689e956",
        format2Revised = "57817562bf8bd69e15b9aef6b534e3254e6df14318768a08a811af0cd2d0d418",
        records = listOf(
            RecordLineage(
                event = "record_list.refused",
                revision = 2,
                revisions = listOf("f29d8e07b964d6d28d70cd958cbd528832406e8a22f8f25b31d64f67466ee47b"),
                added = listOf(
                    AddedField("command", 2, "\"0\""),
                    AddedField("withdrawn", 2, "false"),
                ),
                widened = listOf(
                ),
                holders = listOf(
                    RecordHolder("kept", true),
                ),
            ),
        ),
        enums = listOf(
            EnumLineage(
                key = "enum:sce:std/shared/record_command.scxml",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                holders = listOf(
                    EnumHolder("kept", "kind", true),
                ),
            ),
            EnumLineage(
                key = "enum:sce:std/shared/record_refusal.scxml",
                revision = 2,
                revisions = listOf("3ac588a3c4a21b24f14d28b1fcef233ad4398105757a2598b93d4d89f93275e8"),
                added = listOf(
                    AddedVariant("peerRefused", 2),
                ),
                holders = listOf(
                    EnumHolder("last", null, false),
                    EnumHolder("kept", "reason", true),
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
        variables += "last" to SavedValues.optional(vLast) { it.toSaved() }
        variables += "kept" to SavedValues.list(vKept) { it.toSaved() }
        variables += "row" to SavedValues.of(vRow)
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
        vLast = SavedValues.optional(savedGrown.variable("last"), "last") { e, w -> StaticPayloadEnumUnimportedWhyEnum.fromSaved(e, w) }
        vKept = SavedValues.list(savedGrown.variable("kept"), "kept", 2) { e, w -> StaticPayloadEnumUnimportedRefusedRecord.fromSaved(e, w) }
        vRow = SavedValues.uint32(savedGrown.variable("row"), "row")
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
        SavedValues.optional(savedGrown.variable("last"), "last") { e, w -> StaticPayloadEnumUnimportedWhyEnum.fromSaved(e, w) }
        SavedValues.list(savedGrown.variable("kept"), "kept", 2) { e, w -> StaticPayloadEnumUnimportedRefusedRecord.fromSaved(e, w) }
        SavedValues.uint32(savedGrown.variable("row"), "row")
        SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingRecordListRefusedPayload: StaticPayloadEnumUnimportedRecordListRefusedPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticPayloadEnumUnimportedEvent, metadata: EventMetadata) {
        pendingRecordListRefusedPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticPayloadEnumUnimportedRecordListRefusedPayload -> pendingRecordListRefusedPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticPayloadEnumUnimportedEvent.RecordList.Refused) {
                    val fields = EventPayload.decode(metadata.data, "{\"command\":\"0\",\"withdrawn\":false}")
                    pendingRecordListRefusedPayload = StaticPayloadEnumUnimportedRecordListRefusedPayload(fields.uint32("id"), fields.uint16("field"), fields.string("kind").let { name -> StaticPayloadEnumUnimportedRecordCommandEnum.entries.firstOrNull { it.declaredName == name } ?: throw fields.field("kind").unknownVariant(name, "record_command") }, fields.string("reason").let { name -> StaticPayloadEnumUnimportedWhyEnum.entries.firstOrNull { it.declaredName == name } ?: throw fields.field("reason").unknownVariant(name, "Why") }, fields.uint64("command"), fields.boolean("withdrawn"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.refused` — binds the event name and the payload field values in one call.
    fun raiseRecordListRefused(id: UInt, field: UShort, kind: StaticPayloadEnumUnimportedRecordCommandEnum, reason: StaticPayloadEnumUnimportedWhyEnum, command: ULong, withdrawn: Boolean) {
        send(
            StaticPayloadEnumUnimportedEvent.RecordList.Refused,
            EventMetadata(
                type = "external",
                typedPayload = StaticPayloadEnumUnimportedRecordListRefusedPayload(id, field, kind, reason, command, withdrawn),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("id" to id, "field" to field, "kind" to kind.declaredName, "reason" to reason.declaredName, "command" to command, "withdrawn" to withdrawn))
            )
        )
    }


    override val initialState: StaticPayloadEnumUnimportedState = StaticPayloadEnumUnimportedState.Listening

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
    override val documentInitialTargets: List<EntryTarget<StaticPayloadEnumUnimportedState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticPayloadEnumUnimportedState, HistoryId>> =
            listOf(StateTarget(StaticPayloadEnumUnimportedState.Listening))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: listening's transition 0, as the microstep reads it.
        val transitionListeningAt0 = EnabledTransition<StaticPayloadEnumUnimportedState, HistoryId>(
            StaticPayloadEnumUnimportedState.Listening,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticPayloadEnumUnimportedState? = when (stateId) {
        "listening" -> StaticPayloadEnumUnimportedState.Listening
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticPayloadEnumUnimportedState): String = when (state) {
        is StaticPayloadEnumUnimportedState.Listening -> "listening"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticPayloadEnumUnimportedState): Int = when (state) {
        is StaticPayloadEnumUnimportedState.Listening -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticPayloadEnumUnimportedEvent? = when (name) {
        "record_list.refused" -> StaticPayloadEnumUnimportedEvent.RecordList.Refused
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticPayloadEnumUnimportedEvent): String? = when (event) {
        is StaticPayloadEnumUnimportedEvent.RecordList.Refused -> "record_list.refused"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticPayloadEnumUnimportedState, event: StaticPayloadEnumUnimportedEvent?): EnabledTransition<StaticPayloadEnumUnimportedState, HistoryId>? = when (state) {
        is StaticPayloadEnumUnimportedState.Listening -> firstEnabledTransitionOfListening(state, event)
    }


    // listening's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfListening(state: StaticPayloadEnumUnimportedState, event: StaticPayloadEnumUnimportedEvent?): EnabledTransition<StaticPayloadEnumUnimportedState, HistoryId>? = when {
        event is StaticPayloadEnumUnimportedEvent.RecordList.Refused -> TransitionsPart0.transitionListeningAt0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_payload_enum_unimported.scxml:18 :: _machine
    override fun onEntry(state: StaticPayloadEnumUnimportedState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticPayloadEnumUnimportedState.Listening -> onEntryOfListening()
        }
    }


    private fun onEntryOfListening() {
                // SCE-MAP: static_payload_enum_unimported.scxml:28 :: listening :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_payload_enum_unimported.scxml:18 :: _machine
    override fun onExit(state: StaticPayloadEnumUnimportedState) {
        when (state) {
            is StaticPayloadEnumUnimportedState.Listening -> onExitOfListening()
        }
    }


    private fun onExitOfListening() {
                // SCE-MAP: static_payload_enum_unimported.scxml:28 :: listening :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_payload_enum_unimported.scxml:18 :: _machine
    override fun executeTransitionContent(source: StaticPayloadEnumUnimportedState, transitionIndex: Int) {
        when (source) {
            is StaticPayloadEnumUnimportedState.Listening -> transitionContentOfListening(transitionIndex)
        }
    }


    // The content of `listening`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfListening(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfListeningAt0()
            else -> {}
        }
    }


    private fun transitionContentOfListeningAt0() {
                // SCE-MAP: static_payload_enum_unimported.scxml:29 :: listening :: _transition_0
                if (pendingRecordListRefusedPayload == null) {
                    return
                }

            vLast = pendingRecordListRefusedPayload!!.reason

            vRow = pendingRecordListRefusedPayload!!.id

            if (if (vKept.size < 2) { vKept = vKept + (StaticPayloadEnumUnimportedRefusedRecord(id = pendingRecordListRefusedPayload!!.id, field = pendingRecordListRefusedPayload!!.field, kind = pendingRecordListRefusedPayload!!.kind, reason = pendingRecordListRefusedPayload!!.reason, command = pendingRecordListRefusedPayload!!.command, withdrawn = pendingRecordListRefusedPayload!!.withdrawn)); false } else { true }) {
                return
            }

            if (try { vRefusals = com.sce.forge.runtime.SceChecked.add(vRefusals, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }
}
