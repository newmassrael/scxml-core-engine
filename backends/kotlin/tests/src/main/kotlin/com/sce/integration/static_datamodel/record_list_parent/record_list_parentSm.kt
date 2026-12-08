// SCE-GENERATED — DO NOT EDIT
// source-hash: 82b82910c187283c177dc6dc842504e00bc5b0ae5edc5a6d46c665765716f060
// source: record_list_parent.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/record_list_parent.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: record_list_parent.scxml:54 :: _machine

package com.sce.integration.static_datamodel.record_list_parent

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface RecordListParentState : State {
    data object Holding : RecordListParentState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface RecordListParentEvent : Event {
    sealed interface Done : RecordListParentEvent {
        data object Invoke : Done
    }
    sealed interface Error : RecordListParentEvent {
        data object Communication : Error
        data object Execution : Error
    }
    sealed interface RecordList : RecordListParentEvent {
        data object Change : RecordList
        data object Clear : RecordList
        data object Confirm : RecordList
        data object Confirmed : RecordList
        data object Edit : RecordList
        data object Join : RecordList
        data object Pending : RecordList
        data object Refused : RecordList
        data object Register : RecordList
        data object Retire : RecordList
        data object Role : RecordList
        data object Room : RecordList
        data object Value : RecordList
        data object Verdict : RecordList
        data object Withdraw : RecordList
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `RecordListParentPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// RecordListParentRecordListChangePayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.change`. Consumers inject it via the `raiseRecordListChange` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListChangePayload(val by: ULong, val wallTime: Long, val counter: UInt, val ops: List<RecordListParentOpRecord>) {
    init {
        com.sce.runtime.ValueBounds.listWithin("ops", ops, 1, 64) { _, _ -> }
    }
}

// RecordListParentRecordListClearPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.clear`. Consumers inject it via the `raiseRecordListClear` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListClearPayload(val id: UInt, val field: UShort, val now: Long, val more: Boolean, val command: ULong)

// RecordListParentRecordListConfirmPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.confirm`. Consumers inject it via the `raiseRecordListConfirm` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListConfirmPayload(val wallTime: Long, val counter: UInt, val command: ULong)

// RecordListParentRecordListEditPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.edit`. Consumers inject it via the `raiseRecordListEdit` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListEditPayload(val id: UInt, val field: UShort, val value: Long, val text: String, val now: Long, val more: Boolean, val command: ULong)

// RecordListParentRecordListJoinPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.join`. Consumers inject it via the `raiseRecordListJoin` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListJoinPayload(val node: ULong, val journal: Boolean)

// RecordListParentRecordListRefusedPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.refused`. Consumers inject it via the `raiseRecordListRefused` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListRefusedPayload(val id: UInt, val field: UShort, val kind: RecordListParentRecordCommandEnum, val reason: RecordListParentRecordRefusalEnum, val command: ULong, val withdrawn: Boolean)

// RecordListParentRecordListRegisterPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.register`. Consumers inject it via the `raiseRecordListRegister` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListRegisterPayload(val id: UInt, val field: UShort, val count: UInt, val value: Long, val text: String, val wallTime: Long, val counter: UInt, val nodeId: ULong)

// RecordListParentRecordListRetirePayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.retire`. Consumers inject it via the `raiseRecordListRetire` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListRetirePayload(val id: UInt, val now: Long, val more: Boolean, val command: ULong)

// RecordListParentRecordListRolePayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.role`. Consumers inject it via the `raiseRecordListRole` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListRolePayload(val node: ULong, val role: UByte)

// RecordListParentRecordListRoomPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.room`. Consumers inject it via the `raiseRecordListRoom` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListRoomPayload(val values: UInt, val history: UInt, val digest: UInt)

// RecordListParentRecordListValuePayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.value`. Consumers inject it via the `raiseRecordListValue` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListValuePayload(val id: UInt, val field: UShort, val ordinal: UInt, val value: Long, val text: String, val wallTime: Long, val counter: UInt, val nodeId: ULong)

// RecordListParentRecordListVerdictPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.verdict`. Consumers inject it via the `raiseRecordListVerdict` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListVerdictPayload(val wallTime: Long, val counter: UInt, val outcome: RecordListParentRecordOutcomeEnum, val reason: RecordListParentRecordRefusalEnum?)

// RecordListParentRecordListWithdrawPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `record_list.withdraw`. Consumers inject it via the `raiseRecordListWithdraw` seam
// on the machine — they never name this class directly.
data class RecordListParentRecordListWithdrawPayload(val wallTime: Long, val counter: UInt, val command: ULong)


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: a `record:Told` datamodel value. */
data class RecordListParentToldRecord(val id: UInt, val field: UShort, val count: UInt, val value: Long, val text: String, val wallTime: Long, val counter: UInt, val nodeId: ULong) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("id" to SavedValues.of(id), "field" to SavedValues.of(field), "count" to SavedValues.of(count), "value" to SavedValues.of(value), "text" to SavedValues.of(text), "wallTime" to SavedValues.of(wallTime), "counter" to SavedValues.of(counter), "nodeId" to SavedValues.of(nodeId))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): RecordListParentToldRecord = RecordListParentToldRecord(id = SavedValues.uint32(SavedValues.field(value, what, "id"), "$what.id"), field = SavedValues.uint16(SavedValues.field(value, what, "field"), "$what.field"), count = SavedValues.uint32(SavedValues.field(value, what, "count"), "$what.count"), value = SavedValues.int64(SavedValues.field(value, what, "value"), "$what.value"), text = SavedValues.string(SavedValues.field(value, what, "text"), "$what.text", 96), wallTime = SavedValues.int64(SavedValues.field(value, what, "wallTime"), "$what.wallTime"), counter = SavedValues.uint32(SavedValues.field(value, what, "counter"), "$what.counter"), nodeId = SavedValues.uint64(SavedValues.field(value, what, "nodeId"), "$what.nodeId"))
    }
}
/** SCE Accepted Subset §2.15: a `record:ToldValue` datamodel value. */
data class RecordListParentToldValueRecord(val id: UInt, val field: UShort, val ordinal: UInt, val value: Long, val text: String, val wallTime: Long, val counter: UInt, val nodeId: ULong) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("id" to SavedValues.of(id), "field" to SavedValues.of(field), "ordinal" to SavedValues.of(ordinal), "value" to SavedValues.of(value), "text" to SavedValues.of(text), "wallTime" to SavedValues.of(wallTime), "counter" to SavedValues.of(counter), "nodeId" to SavedValues.of(nodeId))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): RecordListParentToldValueRecord = RecordListParentToldValueRecord(id = SavedValues.uint32(SavedValues.field(value, what, "id"), "$what.id"), field = SavedValues.uint16(SavedValues.field(value, what, "field"), "$what.field"), ordinal = SavedValues.uint32(SavedValues.field(value, what, "ordinal"), "$what.ordinal"), value = SavedValues.int64(SavedValues.field(value, what, "value"), "$what.value"), text = SavedValues.string(SavedValues.field(value, what, "text"), "$what.text", 96), wallTime = SavedValues.int64(SavedValues.field(value, what, "wallTime"), "$what.wallTime"), counter = SavedValues.uint32(SavedValues.field(value, what, "counter"), "$what.counter"), nodeId = SavedValues.uint64(SavedValues.field(value, what, "nodeId"), "$what.nodeId"))
    }
}
/** SCE Accepted Subset §2.15: an `enum:record_command` datamodel value. */
enum class RecordListParentRecordCommandEnum(val declaredName: String) {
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
        fun fromSaved(value: Any?, what: String): RecordListParentRecordCommandEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of record_command")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): RecordListParentRecordCommandEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
/** SCE Accepted Subset §2.15: an `enum:record_refusal` datamodel value. */
enum class RecordListParentRecordRefusalEnum(val declaredName: String) {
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
        fun fromSaved(value: Any?, what: String): RecordListParentRecordRefusalEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of record_refusal")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): RecordListParentRecordRefusalEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
/** SCE Accepted Subset §2.15: a `record:Refused` datamodel value. */
data class RecordListParentRefusedRecord(val id: UInt, val field: UShort, val kind: RecordListParentRecordCommandEnum, val reason: RecordListParentRecordRefusalEnum, val command: ULong, val withdrawn: Boolean) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("id" to SavedValues.of(id), "field" to SavedValues.of(field), "kind" to kind.toSaved(), "reason" to reason.toSaved(), "command" to SavedValues.of(command), "withdrawn" to SavedValues.of(withdrawn))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): RecordListParentRefusedRecord = RecordListParentRefusedRecord(id = SavedValues.uint32(SavedValues.field(value, what, "id"), "$what.id"), field = SavedValues.uint16(SavedValues.field(value, what, "field"), "$what.field"), kind = RecordListParentRecordCommandEnum.fromSaved(SavedValues.field(value, what, "kind"), "$what.kind"), reason = RecordListParentRecordRefusalEnum.fromSaved(SavedValues.field(value, what, "reason"), "$what.reason"), command = SavedValues.uint64(SavedValues.field(value, what, "command"), "$what.command"), withdrawn = SavedValues.bool(SavedValues.field(value, what, "withdrawn"), "$what.withdrawn"))
    }
}
/** SCE Accepted Subset §2.15: a `record:Op` datamodel value. */
data class RecordListParentOpRecord(val kind: UByte, val id: UInt, val field: UShort, val value: Long, val text: String, val wallTime: Long, val counter: UInt, val nodeId: ULong) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("kind" to SavedValues.of(kind), "id" to SavedValues.of(id), "field" to SavedValues.of(field), "value" to SavedValues.of(value), "text" to SavedValues.of(text), "wallTime" to SavedValues.of(wallTime), "counter" to SavedValues.of(counter), "nodeId" to SavedValues.of(nodeId))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): RecordListParentOpRecord = RecordListParentOpRecord(kind = SavedValues.uint8(SavedValues.field(value, what, "kind"), "$what.kind"), id = SavedValues.uint32(SavedValues.field(value, what, "id"), "$what.id"), field = SavedValues.uint16(SavedValues.field(value, what, "field"), "$what.field"), value = SavedValues.int64(SavedValues.field(value, what, "value"), "$what.value"), text = SavedValues.string(SavedValues.field(value, what, "text"), "$what.text", 96), wallTime = SavedValues.int64(SavedValues.field(value, what, "wallTime"), "$what.wallTime"), counter = SavedValues.uint32(SavedValues.field(value, what, "counter"), "$what.counter"), nodeId = SavedValues.uint64(SavedValues.field(value, what, "nodeId"), "$what.nodeId"))
    }
}
/** SCE Accepted Subset §2.15: an `enum:record_outcome` datamodel value. */
enum class RecordListParentRecordOutcomeEnum(val declaredName: String) {
    NONE("none"),
    ACCEPTED("accepted"),
    HELD("held"),
    WAITING("waiting"),
    REFUSED("refused");

    /** This value as a saved state writes it. */
    fun toSaved(): Any = declaredName

    /** The number the enum document declares for this value. */
    fun toUnderlying(): UByte = when (this) {
        NONE -> 0u.toUByte()
        ACCEPTED -> 1u.toUByte()
        HELD -> 2u.toUByte()
        WAITING -> 3u.toUByte()
        REFUSED -> 4u.toUByte()
    }

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): RecordListParentRecordOutcomeEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of record_outcome")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): RecordListParentRecordOutcomeEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
/** The bounds this machine is built with, each by the name `sce:limit` gives it (docs/adr/0050). */
object RecordListParentLimits {
    /** The bound `sce:limit="merge_text"` names, as this build resolved it. */
    const val MERGE_TEXT: UInt = 96u
    /** The bound `sce:limit="shared_typed_text"` names, as this build resolved it. */
    const val SHARED_TYPED_TEXT: UInt = 32u
}
// --- State Machine (W3C SCXML) ---

class RecordListParentStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<RecordListParentState, RecordListParentEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<RecordListParentEvent> = setOf(
        RecordListParentEvent.RecordList.Clear,
        RecordListParentEvent.RecordList.Confirm,
        RecordListParentEvent.RecordList.Confirmed,
        RecordListParentEvent.RecordList.Edit,
        RecordListParentEvent.RecordList.Join,
        RecordListParentEvent.RecordList.Pending,
        RecordListParentEvent.RecordList.Refused,
        RecordListParentEvent.RecordList.Register,
        RecordListParentEvent.RecordList.Retire,
        RecordListParentEvent.RecordList.Role,
        RecordListParentEvent.RecordList.Room,
        RecordListParentEvent.RecordList.Value,
        RecordListParentEvent.RecordList.Verdict,
        RecordListParentEvent.RecordList.Withdraw,
    )

    override fun tracesEventData(event: RecordListParentEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `told` datamodel variable, published (`sce:direction="out"`). */
    private var vTold: UInt = 0.toUInt()

    /** What the published `told` holds. */
    val told: UInt get() = vTold
    /** W3C SCXML 5.2: the `shown` datamodel variable, published (`sce:direction="out"`). */
    private var vShown: RecordListParentToldRecord = RecordListParentToldRecord(id = 0.toUInt(), field = 0.toUShort(), count = 0.toUInt(), value = 0, text = "", wallTime = 0, counter = 0.toUInt(), nodeId = 0.toULong())

    /** What the published `shown` holds. */
    val shown: RecordListParentToldRecord get() = vShown
    /** W3C SCXML 5.2: the `others` datamodel variable, published (`sce:direction="out"`). */
    private var vOthers: List<RecordListParentToldValueRecord> = emptyList()

    /** What the published `others` holds. */
    val others: List<RecordListParentToldValueRecord> get() = vOthers
    /** W3C SCXML 5.2: the `other` datamodel variable, the machine's own. */
    private var vOther: RecordListParentToldValueRecord = RecordListParentToldValueRecord(id = 0.toUInt(), field = 0.toUShort(), ordinal = 0.toUInt(), value = 0, text = "", wallTime = 0, counter = 0.toUInt(), nodeId = 0.toULong())
    /** W3C SCXML 5.2: the `refused` datamodel variable, published (`sce:direction="out"`). */
    private var vRefused: RecordListParentRefusedRecord? = null

    /** What the published `refused` holds. */
    val refused: RecordListParentRefusedRecord? get() = vRefused
    /** W3C SCXML 5.2: the `refusedCount` datamodel variable, published (`sce:direction="out"`). */
    private var vRefusedCount: UInt = 0.toUInt()

    /** What the published `refusedCount` holds. */
    val refusedCount: UInt get() = vRefusedCount
    /** W3C SCXML 5.2: the `pendingCount` datamodel variable, published (`sce:direction="out"`). */
    private var vPendingCount: UInt = 0.toUInt()

    /** What the published `pendingCount` holds. */
    val pendingCount: UInt get() = vPendingCount
    /** W3C SCXML 5.2: the `confirmedCount` datamodel variable, published (`sce:direction="out"`). */
    private var vConfirmedCount: UInt = 0.toUInt()

    /** What the published `confirmedCount` holds. */
    val confirmedCount: UInt get() = vConfirmedCount

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var told: UInt? = null
        var refusedCount: UInt? = null
        var pendingCount: UInt? = null
        var confirmedCount: UInt? = null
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
        vTold = params.told ?: (0.toUInt())
        vShown = RecordListParentToldRecord(id = 0.toUInt(), field = 0.toUShort(), count = 0.toUInt(), value = 0, text = "", wallTime = 0, counter = 0.toUInt(), nodeId = 0.toULong())
        vOthers = emptyList()
        vOther = RecordListParentToldValueRecord(id = 0.toUInt(), field = 0.toUShort(), ordinal = 0.toUInt(), value = 0, text = "", wallTime = 0, counter = 0.toUInt(), nodeId = 0.toULong())
        vRefused = null
        vRefusedCount = params.refusedCount ?: (0.toUInt())
        vPendingCount = params.pendingCount ?: (0.toUInt())
        vConfirmedCount = params.confirmedCount ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val told: UInt,
        val shown: RecordListParentToldRecord,
        val others: List<RecordListParentToldValueRecord>,
        val refused: RecordListParentRefusedRecord?,
        val refusedCount: UInt,
        val pendingCount: UInt,
        val confirmedCount: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<RecordListParentState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        told = vTold,
        shown = vShown,
        others = vOthers,
        refused = vRefused,
        refusedCount = vRefusedCount,
        pendingCount = vPendingCount,
        confirmedCount = vConfirmedCount,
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
        first = "f4004247309949f371b21bfb3fdeb9321081f34037b2b8d4cd093dac9e48af27",
        revised = "339fbcd29a3744cb5e8aad5ff60cf609a4e016d594a75ad0e16e09da7d8e3740",
        format2First = "59405a4de363d3298249985df7fe808d8751057f0ade2fd995dd782f8240e1de",
        format2Revised = "0acbd90302f5ed0754a33f3178756a4d271a985d0773eb02e7e9382bade9955c",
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
                    RecordHolder("refused", false),
                ),
            ),
            RecordLineage(
                event = "record_list.register",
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
            RecordLineage(
                event = "record_list.value",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                widened = listOf(
                ),
                holders = listOf(
                    RecordHolder("others", true),
                    RecordHolder("other", false),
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
                    EnumHolder("refused", "kind", false),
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
                    EnumHolder("refused", "reason", false),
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
        variables += "told" to SavedValues.of(vTold)
        variables += "shown" to vShown.toSaved()
        variables += "others" to SavedValues.list(vOthers) { it.toSaved() }
        variables += "other" to vOther.toSaved()
        variables += "refused" to SavedValues.optional(vRefused) { it.toSaved() }
        variables += "refusedCount" to SavedValues.of(vRefusedCount)
        variables += "pendingCount" to SavedValues.of(vPendingCount)
        variables += "confirmedCount" to SavedValues.of(vConfirmedCount)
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
        vTold = SavedValues.uint32(savedGrown.variable("told"), "told")
        vShown = RecordListParentToldRecord.fromSaved(savedGrown.variable("shown"), "shown")
        vOthers = SavedValues.list(savedGrown.variable("others"), "others", 8) { e, w -> RecordListParentToldValueRecord.fromSaved(e, w) }
        vOther = RecordListParentToldValueRecord.fromSaved(savedGrown.variable("other"), "other")
        vRefused = SavedValues.optional(savedGrown.variable("refused"), "refused") { e, w -> RecordListParentRefusedRecord.fromSaved(e, w) }
        vRefusedCount = SavedValues.uint32(savedGrown.variable("refusedCount"), "refusedCount")
        vPendingCount = SavedValues.uint32(savedGrown.variable("pendingCount"), "pendingCount")
        vConfirmedCount = SavedValues.uint32(savedGrown.variable("confirmedCount"), "confirmedCount")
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
        SavedValues.uint32(savedGrown.variable("told"), "told")
        RecordListParentToldRecord.fromSaved(savedGrown.variable("shown"), "shown")
        SavedValues.list(savedGrown.variable("others"), "others", 8) { e, w -> RecordListParentToldValueRecord.fromSaved(e, w) }
        RecordListParentToldValueRecord.fromSaved(savedGrown.variable("other"), "other")
        SavedValues.optional(savedGrown.variable("refused"), "refused") { e, w -> RecordListParentRefusedRecord.fromSaved(e, w) }
        SavedValues.uint32(savedGrown.variable("refusedCount"), "refusedCount")
        SavedValues.uint32(savedGrown.variable("pendingCount"), "pendingCount")
        SavedValues.uint32(savedGrown.variable("confirmedCount"), "confirmedCount")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // §scxml-6.4: a saved state names the `<invoke>`s whose child is running,
    // and a restore starts each again from its beginning. This document saves
    // only when every invoke is a static child session, a hybrid one among
    // declared candidates, or one a declared host invoker serves.
    override val staticInvokes: List<Pair<String, RecordListParentState>> = listOf(
        "list" to RecordListParentState.Holding,
    )

    override fun restartInvoke(invokeId: String, state: RecordListParentState) = deferStaticInvoke(invokeId, state)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingRecordListChangePayload: RecordListParentRecordListChangePayload? = null
    private var pendingRecordListClearPayload: RecordListParentRecordListClearPayload? = null
    private var pendingRecordListConfirmPayload: RecordListParentRecordListConfirmPayload? = null
    private var pendingRecordListEditPayload: RecordListParentRecordListEditPayload? = null
    private var pendingRecordListJoinPayload: RecordListParentRecordListJoinPayload? = null
    private var pendingRecordListRefusedPayload: RecordListParentRecordListRefusedPayload? = null
    private var pendingRecordListRegisterPayload: RecordListParentRecordListRegisterPayload? = null
    private var pendingRecordListRetirePayload: RecordListParentRecordListRetirePayload? = null
    private var pendingRecordListRolePayload: RecordListParentRecordListRolePayload? = null
    private var pendingRecordListRoomPayload: RecordListParentRecordListRoomPayload? = null
    private var pendingRecordListValuePayload: RecordListParentRecordListValuePayload? = null
    private var pendingRecordListVerdictPayload: RecordListParentRecordListVerdictPayload? = null
    private var pendingRecordListWithdrawPayload: RecordListParentRecordListWithdrawPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: RecordListParentEvent, metadata: EventMetadata) {
        pendingRecordListChangePayload = null
        pendingRecordListClearPayload = null
        pendingRecordListConfirmPayload = null
        pendingRecordListEditPayload = null
        pendingRecordListJoinPayload = null
        pendingRecordListRefusedPayload = null
        pendingRecordListRegisterPayload = null
        pendingRecordListRetirePayload = null
        pendingRecordListRolePayload = null
        pendingRecordListRoomPayload = null
        pendingRecordListValuePayload = null
        pendingRecordListVerdictPayload = null
        pendingRecordListWithdrawPayload = null
        when (val tp = metadata.typedPayload) {
            is RecordListParentRecordListChangePayload -> pendingRecordListChangePayload = tp
            is RecordListParentRecordListClearPayload -> pendingRecordListClearPayload = tp
            is RecordListParentRecordListConfirmPayload -> pendingRecordListConfirmPayload = tp
            is RecordListParentRecordListEditPayload -> pendingRecordListEditPayload = tp
            is RecordListParentRecordListJoinPayload -> pendingRecordListJoinPayload = tp
            is RecordListParentRecordListRefusedPayload -> pendingRecordListRefusedPayload = tp
            is RecordListParentRecordListRegisterPayload -> pendingRecordListRegisterPayload = tp
            is RecordListParentRecordListRetirePayload -> pendingRecordListRetirePayload = tp
            is RecordListParentRecordListRolePayload -> pendingRecordListRolePayload = tp
            is RecordListParentRecordListRoomPayload -> pendingRecordListRoomPayload = tp
            is RecordListParentRecordListValuePayload -> pendingRecordListValuePayload = tp
            is RecordListParentRecordListVerdictPayload -> pendingRecordListVerdictPayload = tp
            is RecordListParentRecordListWithdrawPayload -> pendingRecordListWithdrawPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == RecordListParentEvent.RecordList.Change) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingRecordListChangePayload = RecordListParentRecordListChangePayload(fields.field("by").let { it.uint64() }, fields.field("wallTime").let { it.int64() }, fields.field("counter").let { it.uint32() }, fields.field("ops").let { it.listWithin(1, 64) { it.record(null) { RecordListParentOpRecord(kind = it.field("kind").let { it.uint8() }, id = it.field("id").let { it.uint32() }, field = it.field("field").let { it.uint16() }, value = it.field("value").let { it.int64() }, text = it.field("text").let { it.string(96) }, wallTime = it.field("wallTime").let { it.int64() }, counter = it.field("counter").let { it.uint32() }, nodeId = it.field("nodeId").let { it.uint64() }) } } })
                } else if (event == RecordListParentEvent.RecordList.Clear) {
                    val fields = EventPayload.decode(metadata.data, "{\"command\":\"0\"}")
                    pendingRecordListClearPayload = RecordListParentRecordListClearPayload(fields.uint32("id"), fields.uint16("field"), fields.int64("now"), fields.boolean("more"), fields.uint64("command"))
                } else if (event == RecordListParentEvent.RecordList.Confirm) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingRecordListConfirmPayload = RecordListParentRecordListConfirmPayload(fields.int64("wallTime"), fields.uint32("counter"), fields.uint64("command"))
                } else if (event == RecordListParentEvent.RecordList.Edit) {
                    val fields = EventPayload.decode(metadata.data, "{\"more\":false,\"command\":\"0\"}")
                    pendingRecordListEditPayload = RecordListParentRecordListEditPayload(fields.uint32("id"), fields.uint16("field"), fields.int64("value"), fields.string("text", 32), fields.int64("now"), fields.boolean("more"), fields.uint64("command"))
                } else if (event == RecordListParentEvent.RecordList.Join) {
                    val fields = EventPayload.decode(metadata.data, "{\"journal\":true}")
                    pendingRecordListJoinPayload = RecordListParentRecordListJoinPayload(fields.uint64("node"), fields.boolean("journal"))
                } else if (event == RecordListParentEvent.RecordList.Refused) {
                    val fields = EventPayload.decode(metadata.data, "{\"command\":\"0\",\"withdrawn\":false}")
                    pendingRecordListRefusedPayload = RecordListParentRecordListRefusedPayload(fields.uint32("id"), fields.uint16("field"), fields.string("kind").let { name -> RecordListParentRecordCommandEnum.entries.firstOrNull { it.declaredName == name } ?: throw fields.field("kind").unknownVariant(name, "record_command") }, fields.string("reason").let { name -> RecordListParentRecordRefusalEnum.entries.firstOrNull { it.declaredName == name } ?: throw fields.field("reason").unknownVariant(name, "record_refusal") }, fields.uint64("command"), fields.boolean("withdrawn"))
                } else if (event == RecordListParentEvent.RecordList.Register) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingRecordListRegisterPayload = RecordListParentRecordListRegisterPayload(fields.uint32("id"), fields.uint16("field"), fields.uint32("count"), fields.int64("value"), fields.string("text", 96), fields.int64("wallTime"), fields.uint32("counter"), fields.uint64("nodeId"))
                } else if (event == RecordListParentEvent.RecordList.Retire) {
                    val fields = EventPayload.decode(metadata.data, "{\"command\":\"0\"}")
                    pendingRecordListRetirePayload = RecordListParentRecordListRetirePayload(fields.uint32("id"), fields.int64("now"), fields.boolean("more"), fields.uint64("command"))
                } else if (event == RecordListParentEvent.RecordList.Role) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingRecordListRolePayload = RecordListParentRecordListRolePayload(fields.uint64("node"), fields.uint8("role"))
                } else if (event == RecordListParentEvent.RecordList.Room) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingRecordListRoomPayload = RecordListParentRecordListRoomPayload(fields.uint32("values"), fields.uint32("history"), fields.uint32("digest"))
                } else if (event == RecordListParentEvent.RecordList.Value) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingRecordListValuePayload = RecordListParentRecordListValuePayload(fields.uint32("id"), fields.uint16("field"), fields.uint32("ordinal"), fields.int64("value"), fields.string("text", 96), fields.int64("wallTime"), fields.uint32("counter"), fields.uint64("nodeId"))
                } else if (event == RecordListParentEvent.RecordList.Verdict) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingRecordListVerdictPayload = RecordListParentRecordListVerdictPayload(fields.int64("wallTime"), fields.uint32("counter"), fields.string("outcome").let { name -> RecordListParentRecordOutcomeEnum.entries.firstOrNull { it.declaredName == name } ?: throw fields.field("outcome").unknownVariant(name, "record_outcome") }, fields.optional("reason") { _ -> fields.string("reason").let { name -> RecordListParentRecordRefusalEnum.entries.firstOrNull { it.declaredName == name } ?: throw fields.field("reason").unknownVariant(name, "record_refusal") } })
                } else if (event == RecordListParentEvent.RecordList.Withdraw) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingRecordListWithdrawPayload = RecordListParentRecordListWithdrawPayload(fields.int64("wallTime"), fields.uint32("counter"), fields.uint64("command"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.change` — binds the event name and the payload field values in one call.
    fun raiseRecordListChange(by: ULong, wallTime: Long, counter: UInt, ops: List<RecordListParentOpRecord>) {
        val scePayload = RecordListParentRecordListChangePayload(by, wallTime, counter, ops)
        send(
            RecordListParentEvent.RecordList.Change,
            EventMetadata(
                type = "external",
                typedPayload = scePayload,
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = com.sce.runtime.EventPayload.recordJson(mapOf<String, Any?>("by" to com.sce.runtime.EventPayload.valueJson(scePayload.by), "wallTime" to com.sce.runtime.EventPayload.valueJson(scePayload.wallTime), "counter" to com.sce.runtime.EventPayload.valueJson(scePayload.counter), "ops" to com.sce.runtime.EventPayload.listJson(scePayload.ops) { com.sce.runtime.EventPayload.recordJson(mapOf<String, Any?>("kind" to com.sce.runtime.EventPayload.valueJson(it.kind), "id" to com.sce.runtime.EventPayload.valueJson(it.id), "field" to com.sce.runtime.EventPayload.valueJson(it.field), "value" to com.sce.runtime.EventPayload.valueJson(it.value), "text" to com.sce.runtime.EventPayload.valueJson(it.text), "wallTime" to com.sce.runtime.EventPayload.valueJson(it.wallTime), "counter" to com.sce.runtime.EventPayload.valueJson(it.counter), "nodeId" to com.sce.runtime.EventPayload.valueJson(it.nodeId))) })).json
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.clear` — binds the event name and the payload field values in one call.
    fun raiseRecordListClear(id: UInt, field: UShort, now: Long, more: Boolean, command: ULong) {
        send(
            RecordListParentEvent.RecordList.Clear,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListClearPayload(id, field, now, more, command),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("id" to id, "field" to field, "now" to now, "more" to more, "command" to command))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.confirm` — binds the event name and the payload field values in one call.
    fun raiseRecordListConfirm(wallTime: Long, counter: UInt, command: ULong) {
        send(
            RecordListParentEvent.RecordList.Confirm,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListConfirmPayload(wallTime, counter, command),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("wallTime" to wallTime, "counter" to counter, "command" to command))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.edit` — binds the event name and the payload field values in one call.
    fun raiseRecordListEdit(id: UInt, field: UShort, value: Long, text: String, now: Long, more: Boolean, command: ULong) {
        send(
            RecordListParentEvent.RecordList.Edit,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListEditPayload(id, field, value, text, now, more, command),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("id" to id, "field" to field, "value" to value, "text" to text, "now" to now, "more" to more, "command" to command))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.join` — binds the event name and the payload field values in one call.
    fun raiseRecordListJoin(node: ULong, journal: Boolean) {
        send(
            RecordListParentEvent.RecordList.Join,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListJoinPayload(node, journal),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("node" to node, "journal" to journal))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.refused` — binds the event name and the payload field values in one call.
    fun raiseRecordListRefused(id: UInt, field: UShort, kind: RecordListParentRecordCommandEnum, reason: RecordListParentRecordRefusalEnum, command: ULong, withdrawn: Boolean) {
        send(
            RecordListParentEvent.RecordList.Refused,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListRefusedPayload(id, field, kind, reason, command, withdrawn),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("id" to id, "field" to field, "kind" to kind.declaredName, "reason" to reason.declaredName, "command" to command, "withdrawn" to withdrawn))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.register` — binds the event name and the payload field values in one call.
    fun raiseRecordListRegister(id: UInt, field: UShort, count: UInt, value: Long, text: String, wallTime: Long, counter: UInt, nodeId: ULong) {
        send(
            RecordListParentEvent.RecordList.Register,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListRegisterPayload(id, field, count, value, text, wallTime, counter, nodeId),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("id" to id, "field" to field, "count" to count, "value" to value, "text" to text, "wallTime" to wallTime, "counter" to counter, "nodeId" to nodeId))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.retire` — binds the event name and the payload field values in one call.
    fun raiseRecordListRetire(id: UInt, now: Long, more: Boolean, command: ULong) {
        send(
            RecordListParentEvent.RecordList.Retire,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListRetirePayload(id, now, more, command),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("id" to id, "now" to now, "more" to more, "command" to command))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.role` — binds the event name and the payload field values in one call.
    fun raiseRecordListRole(node: ULong, role: UByte) {
        send(
            RecordListParentEvent.RecordList.Role,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListRolePayload(node, role),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("node" to node, "role" to role))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.room` — binds the event name and the payload field values in one call.
    fun raiseRecordListRoom(values: UInt, history: UInt, digest: UInt) {
        send(
            RecordListParentEvent.RecordList.Room,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListRoomPayload(values, history, digest),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("values" to values, "history" to history, "digest" to digest))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.value` — binds the event name and the payload field values in one call.
    fun raiseRecordListValue(id: UInt, field: UShort, ordinal: UInt, value: Long, text: String, wallTime: Long, counter: UInt, nodeId: ULong) {
        send(
            RecordListParentEvent.RecordList.Value,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListValuePayload(id, field, ordinal, value, text, wallTime, counter, nodeId),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("id" to id, "field" to field, "ordinal" to ordinal, "value" to value, "text" to text, "wallTime" to wallTime, "counter" to counter, "nodeId" to nodeId))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.verdict` — binds the event name and the payload field values in one call.
    fun raiseRecordListVerdict(wallTime: Long, counter: UInt, outcome: RecordListParentRecordOutcomeEnum, reason: RecordListParentRecordRefusalEnum?) {
        send(
            RecordListParentEvent.RecordList.Verdict,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListVerdictPayload(wallTime, counter, outcome, reason),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("wallTime" to wallTime, "counter" to counter, "outcome" to outcome.declaredName, "reason" to reason?.declaredName))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `record_list.withdraw` — binds the event name and the payload field values in one call.
    fun raiseRecordListWithdraw(wallTime: Long, counter: UInt, command: ULong) {
        send(
            RecordListParentEvent.RecordList.Withdraw,
            EventMetadata(
                type = "external",
                typedPayload = RecordListParentRecordListWithdrawPayload(wallTime, counter, command),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("wallTime" to wallTime, "counter" to counter, "command" to command))
            )
        )
    }


    override val initialState: RecordListParentState = RecordListParentState.Holding

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = true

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
    override val documentInitialTargets: List<EntryTarget<RecordListParentState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<RecordListParentState, HistoryId>> =
            listOf(StateTarget(RecordListParentState.Holding))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: holding's transition 0, as the microstep reads it.
        val transitionHoldingAt0 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 1, as the microstep reads it.
        val transitionHoldingAt1 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 2, as the microstep reads it.
        val transitionHoldingAt2 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 3, as the microstep reads it.
        val transitionHoldingAt3 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 4, as the microstep reads it.
        val transitionHoldingAt4 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 5, as the microstep reads it.
        val transitionHoldingAt5 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 6, as the microstep reads it.
        val transitionHoldingAt6 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 7, as the microstep reads it.
        val transitionHoldingAt7 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            7,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 8, as the microstep reads it.
        val transitionHoldingAt8 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            8,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 9, as the microstep reads it.
        val transitionHoldingAt9 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            9,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 10, as the microstep reads it.
        val transitionHoldingAt10 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            10,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 11, as the microstep reads it.
        val transitionHoldingAt11 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            11,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 12, as the microstep reads it.
        val transitionHoldingAt12 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            12,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 13, as the microstep reads it.
        val transitionHoldingAt13 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            13,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: holding's transition 14, as the microstep reads it.
        val transitionHoldingAt14 = EnabledTransition<RecordListParentState, HistoryId>(
            RecordListParentState.Holding,
            emptyList(),
            14,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): RecordListParentState? = when (stateId) {
        "holding" -> RecordListParentState.Holding
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: RecordListParentState): String = when (state) {
        is RecordListParentState.Holding -> "holding"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: RecordListParentState): Int = when (state) {
        is RecordListParentState.Holding -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): RecordListParentEvent? = when (name) {
        "done.invoke" -> RecordListParentEvent.Done.Invoke
        "error.communication" -> RecordListParentEvent.Error.Communication
        "error.execution" -> RecordListParentEvent.Error.Execution
        "record_list.change" -> RecordListParentEvent.RecordList.Change
        "record_list.clear" -> RecordListParentEvent.RecordList.Clear
        "record_list.confirm" -> RecordListParentEvent.RecordList.Confirm
        "record_list.confirmed" -> RecordListParentEvent.RecordList.Confirmed
        "record_list.edit" -> RecordListParentEvent.RecordList.Edit
        "record_list.join" -> RecordListParentEvent.RecordList.Join
        "record_list.pending" -> RecordListParentEvent.RecordList.Pending
        "record_list.refused" -> RecordListParentEvent.RecordList.Refused
        "record_list.register" -> RecordListParentEvent.RecordList.Register
        "record_list.retire" -> RecordListParentEvent.RecordList.Retire
        "record_list.role" -> RecordListParentEvent.RecordList.Role
        "record_list.room" -> RecordListParentEvent.RecordList.Room
        "record_list.value" -> RecordListParentEvent.RecordList.Value
        "record_list.verdict" -> RecordListParentEvent.RecordList.Verdict
        "record_list.withdraw" -> RecordListParentEvent.RecordList.Withdraw
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: RecordListParentEvent): String? = when (event) {
        is RecordListParentEvent.Done.Invoke -> "done.invoke"
        is RecordListParentEvent.Error.Communication -> "error.communication"
        is RecordListParentEvent.Error.Execution -> "error.execution"
        is RecordListParentEvent.RecordList.Change -> "record_list.change"
        is RecordListParentEvent.RecordList.Clear -> "record_list.clear"
        is RecordListParentEvent.RecordList.Confirm -> "record_list.confirm"
        is RecordListParentEvent.RecordList.Confirmed -> "record_list.confirmed"
        is RecordListParentEvent.RecordList.Edit -> "record_list.edit"
        is RecordListParentEvent.RecordList.Join -> "record_list.join"
        is RecordListParentEvent.RecordList.Pending -> "record_list.pending"
        is RecordListParentEvent.RecordList.Refused -> "record_list.refused"
        is RecordListParentEvent.RecordList.Register -> "record_list.register"
        is RecordListParentEvent.RecordList.Retire -> "record_list.retire"
        is RecordListParentEvent.RecordList.Role -> "record_list.role"
        is RecordListParentEvent.RecordList.Room -> "record_list.room"
        is RecordListParentEvent.RecordList.Value -> "record_list.value"
        is RecordListParentEvent.RecordList.Verdict -> "record_list.verdict"
        is RecordListParentEvent.RecordList.Withdraw -> "record_list.withdraw"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: RecordListParentState, event: RecordListParentEvent?): EnabledTransition<RecordListParentState, HistoryId>? = when (state) {
        is RecordListParentState.Holding -> firstEnabledTransitionOfHolding(state, event)
    }


    // holding's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfHolding(state: RecordListParentState, event: RecordListParentEvent?): EnabledTransition<RecordListParentState, HistoryId>? = when {
        event is RecordListParentEvent.RecordList.Join -> TransitionsPart0.transitionHoldingAt0
        event is RecordListParentEvent.RecordList.Edit -> TransitionsPart0.transitionHoldingAt1
        event is RecordListParentEvent.RecordList.Clear -> TransitionsPart0.transitionHoldingAt2
        event is RecordListParentEvent.RecordList.Retire -> TransitionsPart0.transitionHoldingAt3
        event is RecordListParentEvent.RecordList.Verdict -> TransitionsPart0.transitionHoldingAt4
        event is RecordListParentEvent.RecordList.Confirm -> TransitionsPart0.transitionHoldingAt5
        event is RecordListParentEvent.RecordList.Withdraw -> TransitionsPart0.transitionHoldingAt6
        event is RecordListParentEvent.RecordList.Role -> TransitionsPart0.transitionHoldingAt7
        event is RecordListParentEvent.RecordList.Room -> TransitionsPart0.transitionHoldingAt8
        event is RecordListParentEvent.RecordList.Change -> TransitionsPart0.transitionHoldingAt9
        event is RecordListParentEvent.RecordList.Register -> TransitionsPart0.transitionHoldingAt10
        event is RecordListParentEvent.RecordList.Value -> TransitionsPart0.transitionHoldingAt11
        event is RecordListParentEvent.RecordList.Refused -> TransitionsPart0.transitionHoldingAt12
        event is RecordListParentEvent.RecordList.Pending -> TransitionsPart0.transitionHoldingAt13
        event is RecordListParentEvent.RecordList.Confirmed -> TransitionsPart0.transitionHoldingAt14
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: record_list_parent.scxml:54 :: _machine
    override fun onEntry(state: RecordListParentState, isDefaultEntry: Boolean) {
        when (state) {
            is RecordListParentState.Holding -> onEntryOfHolding()
        }
    }


    private fun onEntryOfHolding() {
                // SCE-MAP: record_list_parent.scxml:106 :: holding :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("list", RecordListParentState.Holding)
    }

    // W3C SCXML 6.4: defer the start of the child session of the
    // `<invoke type="scxml">` (a static child, or a hybrid one that names its
    // child by `srcexpr`) `invokeId`, held by `state`, to the macrostep's
    // end. One body for the two things that start a child: entering the state
    // (`onEntry` above) and a restore, which starts again each running
    // invocation a saved state lists (`restartInvoke`). The child is not saved,
    // so what a restore needs is exactly what entering the state does, and two
    // spellings of it would be two places a change to one is forgotten in the
    // other. A state that exits before the macrostep ends cancels the entry
    // (`cancelPendingInvokesForState`) in either case.
    //
    // Each invoke's start is a method of its own (`startInvokeOf<State>At<n>`,
    // `n` its place among its state's invokes), and this dispatches to it with
    // one call an arm, for the reason `onEntry` does.
    private fun deferStaticInvoke(invokeId: String, state: RecordListParentState) {
        when (invokeId) {
            "list" -> startInvokeOfHoldingAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfHoldingAt0(state: RecordListParentState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "holding.${nextInvokeStart("list")}.list"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(RecordListParentSceSynthInvokeListStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = RecordListParentSceSynthInvokeListStateMachine.InvokeParams()
                    childSeed.announce = true
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("list", childSM, false, RecordListParentEvent.Done.Invoke, "", generatedInvokeId, "", "record_list_parent__sce_synth_invoke__list", "list")
                }
            }
    }

    // docs/adr/0045, section 3, steps 1 and 3: the machine of a running child a
    // saved state lists, built as the `<invoke>` that started it builds it and
    // with what a start does with the child once built. Nothing is evaluated here:
    // no `<param>`, no `srcexpr`, no `idlocation` — the child resumes where it
    // stood, and a hybrid child is the candidate its saved `document` names,
    // whatever the `srcexpr` reads now.
    //
    // Each invoke's child is built by a method of its own
    // (`savedChildOf<State>At<n>`), and this dispatches to it with one
    // call an arm, for the reason `onEntry` does.
    override fun buildSavedChild(child: SavedChild): ResumedChild<RecordListParentEvent> = when (child.id) {
        "list" -> savedChildOfHoldingAt0(child)
        else -> throw StateRefusal("the document has no child session '${child.id}'")
    }


    private fun savedChildOfHoldingAt0(child: SavedChild): ResumedChild<RecordListParentEvent> =
        if (child.document == "record_list_parent__sce_synth_invoke__list") {
            ResumedChild(
                RecordListParentSceSynthInvokeListStateMachine(),
                false, RecordListParentEvent.Done.Invoke, "", "", "list",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: record_list_parent.scxml:54 :: _machine
    override fun onExit(state: RecordListParentState) {
        when (state) {
            is RecordListParentState.Holding -> onExitOfHolding()
        }
    }


    private fun onExitOfHolding() {
                // SCE-MAP: record_list_parent.scxml:106 :: holding :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(RecordListParentState.Holding)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("list")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: record_list_parent.scxml:54 :: _machine
    override fun executeTransitionContent(source: RecordListParentState, transitionIndex: Int) {
        when (source) {
            is RecordListParentState.Holding -> transitionContentOfHolding(transitionIndex)
        }
    }


    // The content of `holding`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfHolding(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfHoldingAt0()
            1 -> transitionContentOfHoldingAt1()
            2 -> transitionContentOfHoldingAt2()
            3 -> transitionContentOfHoldingAt3()
            4 -> transitionContentOfHoldingAt4()
            5 -> transitionContentOfHoldingAt5()
            6 -> transitionContentOfHoldingAt6()
            7 -> transitionContentOfHoldingAt7()
            8 -> transitionContentOfHoldingAt8()
            9 -> transitionContentOfHoldingAt9()
            10 -> transitionContentOfHoldingAt10()
            11 -> transitionContentOfHoldingAt11()
            12 -> transitionContentOfHoldingAt12()
            13 -> transitionContentOfHoldingAt13()
            14 -> transitionContentOfHoldingAt14()
            else -> {}
        }
    }


    private fun transitionContentOfHoldingAt0() {
                // SCE-MAP: record_list_parent.scxml:112 :: holding :: _transition_0
                if (pendingRecordListJoinPayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "node", (pendingRecordListJoinPayload!!.node).toString())

            putParam(sendPayload, "journal", pendingRecordListJoinPayload!!.journal)

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.join", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_0")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt1() {
                // SCE-MAP: record_list_parent.scxml:118 :: holding :: _transition_1
                if (pendingRecordListEditPayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "id", (pendingRecordListEditPayload!!.id).toLong())

            putParam(sendPayload, "field", (pendingRecordListEditPayload!!.field).toLong())

            putParam(sendPayload, "value", (pendingRecordListEditPayload!!.value).toString())

            putParam(sendPayload, "text", pendingRecordListEditPayload!!.text)

            putParam(sendPayload, "now", (pendingRecordListEditPayload!!.now).toString())

            putParam(sendPayload, "more", pendingRecordListEditPayload!!.more)

            putParam(sendPayload, "command", (pendingRecordListEditPayload!!.command).toString())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.edit", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_1")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt2() {
                // SCE-MAP: record_list_parent.scxml:129 :: holding :: _transition_2
                if (pendingRecordListClearPayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "id", (pendingRecordListClearPayload!!.id).toLong())

            putParam(sendPayload, "field", (pendingRecordListClearPayload!!.field).toLong())

            putParam(sendPayload, "now", (pendingRecordListClearPayload!!.now).toString())

            putParam(sendPayload, "more", pendingRecordListClearPayload!!.more)

            putParam(sendPayload, "command", (pendingRecordListClearPayload!!.command).toString())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.clear", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_2")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt3() {
                // SCE-MAP: record_list_parent.scxml:138 :: holding :: _transition_3
                if (pendingRecordListRetirePayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "id", (pendingRecordListRetirePayload!!.id).toLong())

            putParam(sendPayload, "now", (pendingRecordListRetirePayload!!.now).toString())

            putParam(sendPayload, "more", pendingRecordListRetirePayload!!.more)

            putParam(sendPayload, "command", (pendingRecordListRetirePayload!!.command).toString())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.retire", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_3")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt4() {
                // SCE-MAP: record_list_parent.scxml:148 :: holding :: _transition_4
                if (pendingRecordListVerdictPayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "wallTime", (pendingRecordListVerdictPayload!!.wallTime).toString())

            putParam(sendPayload, "counter", (pendingRecordListVerdictPayload!!.counter).toLong())

            putParam(sendPayload, "outcome", (pendingRecordListVerdictPayload!!.outcome).declaredName)

            putParam(sendPayload, "reason", (pendingRecordListVerdictPayload!!.reason)?.let { scePresent -> (scePresent).declaredName })

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.verdict", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_4")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt5() {
                // SCE-MAP: record_list_parent.scxml:156 :: holding :: _transition_5
                if (pendingRecordListConfirmPayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "wallTime", (pendingRecordListConfirmPayload!!.wallTime).toString())

            putParam(sendPayload, "counter", (pendingRecordListConfirmPayload!!.counter).toLong())

            putParam(sendPayload, "command", (pendingRecordListConfirmPayload!!.command).toString())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.confirm", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_5")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt6() {
                // SCE-MAP: record_list_parent.scxml:163 :: holding :: _transition_6
                if (pendingRecordListWithdrawPayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "wallTime", (pendingRecordListWithdrawPayload!!.wallTime).toString())

            putParam(sendPayload, "counter", (pendingRecordListWithdrawPayload!!.counter).toLong())

            putParam(sendPayload, "command", (pendingRecordListWithdrawPayload!!.command).toString())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.withdraw", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_6")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt7() {
                // SCE-MAP: record_list_parent.scxml:170 :: holding :: _transition_7
                if (pendingRecordListRolePayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "node", (pendingRecordListRolePayload!!.node).toString())

            putParam(sendPayload, "role", (pendingRecordListRolePayload!!.role).toLong())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.role", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_7")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt8() {
                // SCE-MAP: record_list_parent.scxml:176 :: holding :: _transition_8
                if (pendingRecordListRoomPayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "values", (pendingRecordListRoomPayload!!.values).toLong())

            putParam(sendPayload, "history", (pendingRecordListRoomPayload!!.history).toLong())

            putParam(sendPayload, "digest", (pendingRecordListRoomPayload!!.digest).toLong())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.room", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_8")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt9() {
                // SCE-MAP: record_list_parent.scxml:185 :: holding :: _transition_9
                if (pendingRecordListChangePayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "by", (pendingRecordListChangePayload!!.by).toString())

            putParam(sendPayload, "wallTime", (pendingRecordListChangePayload!!.wallTime).toString())

            putParam(sendPayload, "counter", (pendingRecordListChangePayload!!.counter).toLong())

            putParam(sendPayload, "ops", pendingRecordListChangePayload!!.ops.map { mapOf<String, Any?>("kind" to it.kind.toLong(), "id" to it.id.toLong(), "field" to it.field.toLong(), "value" to it.value.toString(), "text" to it.text, "wallTime" to it.wallTime.toString(), "counter" to it.counter.toLong(), "nodeId" to it.nodeId.toString()) })

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("list", "record_list.change", sendData)) {
                raisePlatformError(RecordListParentEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_list'> names an invocation that is not running", "__send_9")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfHoldingAt10() {
                // SCE-MAP: record_list_parent.scxml:196 :: holding :: _transition_10
                if (pendingRecordListRegisterPayload == null) {
                    return
                }

            vShown = vShown.copy(id = pendingRecordListRegisterPayload!!.id)

            vShown = vShown.copy(field = pendingRecordListRegisterPayload!!.field)

            vShown = vShown.copy(count = pendingRecordListRegisterPayload!!.count)

            vShown = vShown.copy(value = pendingRecordListRegisterPayload!!.value)

            vShown = vShown.copy(text = pendingRecordListRegisterPayload!!.text)

            vShown = vShown.copy(wallTime = pendingRecordListRegisterPayload!!.wallTime)

            vShown = vShown.copy(counter = pendingRecordListRegisterPayload!!.counter)

            vShown = vShown.copy(nodeId = pendingRecordListRegisterPayload!!.nodeId)

            vOthers = emptyList()

            if (try { vTold = com.sce.forge.runtime.SceChecked.add(vTold, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(RecordListParentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='told'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfHoldingAt11() {
                // SCE-MAP: record_list_parent.scxml:208 :: holding :: _transition_11
                if (pendingRecordListValuePayload == null) {
                    return
                }

            vOther = vOther.copy(id = pendingRecordListValuePayload!!.id)

            vOther = vOther.copy(field = pendingRecordListValuePayload!!.field)

            vOther = vOther.copy(ordinal = pendingRecordListValuePayload!!.ordinal)

            vOther = vOther.copy(value = pendingRecordListValuePayload!!.value)

            vOther = vOther.copy(text = pendingRecordListValuePayload!!.text)

            vOther = vOther.copy(wallTime = pendingRecordListValuePayload!!.wallTime)

            vOther = vOther.copy(counter = pendingRecordListValuePayload!!.counter)

            vOther = vOther.copy(nodeId = pendingRecordListValuePayload!!.nodeId)

            if (if (vOthers.size < 8) { vOthers = vOthers + (vOther); false } else { raisePlatformError(RecordListParentEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='others'>: the list already holds its capacity of 8"); true }) {
                return
            }

            if (try { vTold = com.sce.forge.runtime.SceChecked.add(vTold, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(RecordListParentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='told'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfHoldingAt12() {
                // SCE-MAP: record_list_parent.scxml:223 :: holding :: _transition_12
                if (pendingRecordListRefusedPayload == null) {
                    return
                }

            vRefused = RecordListParentRefusedRecord(id = pendingRecordListRefusedPayload!!.id, field = pendingRecordListRefusedPayload!!.field, kind = pendingRecordListRefusedPayload!!.kind, reason = pendingRecordListRefusedPayload!!.reason, command = pendingRecordListRefusedPayload!!.command, withdrawn = pendingRecordListRefusedPayload!!.withdrawn)

            if (try { vRefusedCount = com.sce.forge.runtime.SceChecked.add(vRefusedCount, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(RecordListParentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='refusedCount'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfHoldingAt13() {
                // SCE-MAP: record_list_parent.scxml:229 :: holding :: _transition_13

            if (try { vPendingCount = com.sce.forge.runtime.SceChecked.add(vPendingCount, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(RecordListParentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='pendingCount'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfHoldingAt14() {
                // SCE-MAP: record_list_parent.scxml:232 :: holding :: _transition_14

            if (try { vConfirmedCount = com.sce.forge.runtime.SceChecked.add(vConfirmedCount, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(RecordListParentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='confirmedCount'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
