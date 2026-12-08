// SCE-GENERATED — DO NOT EDIT
// source-hash: ce082c269b8049640e5be7a31ef9d1c6fc1a304b5b113bf97ad84ec958b895e1
// source: static_composed_content.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_composed_content.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_composed_content.scxml:26 :: _machine

package com.sce.integration.static_datamodel.static_composed_content

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticComposedContentState : State {
    data object Idle : StaticComposedContentState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticComposedContentEvent : Event {
    sealed interface Batch : StaticComposedContentEvent {
        data object Sent : Batch
    }
    sealed interface Error : StaticComposedContentEvent {
        data object Execution : Error
    }
    sealed interface Row : StaticComposedContentEvent {
        data object Listed : Row
        data object Send : Row
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticComposedContentPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticComposedContentBatchSentPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `batch.sent`. Consumers inject it via the `raiseBatchSent` seam
// on the machine — they never name this class directly.
data class StaticComposedContentBatchSentPayload(val items: List<StaticComposedContentItemRecord>, val grid: List<List<UByte>>, val levels: List<StaticComposedContentSignalLevelEnum>, val maybe: List<UShort?>, val spare: List<UByte>?, val note: String, val late: List<UByte>) {
    init {
        com.sce.runtime.ValueBounds.list("items", items, 3) { _, _ -> }
        com.sce.runtime.ValueBounds.list("grid", grid, 2) { scePath0, sceValue0 -> com.sce.runtime.ValueBounds.list(scePath0, sceValue0, 2) { _, _ -> } }
        com.sce.runtime.ValueBounds.list("levels", levels, 2) { _, _ -> }
        com.sce.runtime.ValueBounds.list("maybe", maybe, 2) { _, _ -> }
        com.sce.runtime.ValueBounds.optional("spare", spare) { scePath0, sceValue0 -> com.sce.runtime.ValueBounds.list(scePath0, sceValue0, 2) { _, _ -> } }
        com.sce.runtime.ValueBounds.text("note", note, 4)
        com.sce.runtime.ValueBounds.list("late", late, 2) { _, _ -> }
    }
}

// StaticComposedContentRowListedPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `row.listed`. Consumers inject it via the `raiseRowListed` seam
// on the machine — they never name this class directly.
data class StaticComposedContentRowListedPayload(val id: UInt, val tags: List<UShort>) {
    init {
        com.sce.runtime.ValueBounds.list("tags", tags, 2) { _, _ -> }
    }
}


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: a `record:Row` value that holds a composed value (docs/adr/0086). */
data class StaticComposedContentRowRecord(val id: UInt, val tags: List<UShort>) {
    init {
        com.sce.runtime.ValueBounds.list("tags", tags, 2) { _, _ -> }
    }

    /** What a value is read back from a saved state through (`fromSaved`). */
    companion object
}
/** This value as a saved state writes it. */
fun StaticComposedContentRowRecord.toSaved(): Any = linkedMapOf<String, Any?>("id" to SavedValues.of(this.id), "tags" to SavedValues.list(this.tags) { sceSaved0 -> SavedValues.of(sceSaved0) })

/** The value a saved state holds, refused unless it is one. */
fun StaticComposedContentRowRecord.Companion.fromSaved(value: Any?, what: String): StaticComposedContentRowRecord = StaticComposedContentRowRecord(id = SavedValues.uint32(SavedValues.field(value, what, "id"), "$what.id"), tags = SavedValues.list(SavedValues.field(value, what, "tags"), "$what.tags", 2) { sceSaved0, sceWhat0 -> SavedValues.uint16(sceSaved0, sceWhat0) })
/** SCE Accepted Subset §2.15: an `enum:SignalLevel` datamodel value. */
enum class StaticComposedContentSignalLevelEnum(val declaredName: String) {
    LOW("low"),
    HIGH("high"),
    CRITICAL("critical");

    /** This value as a saved state writes it. */
    fun toSaved(): Any = declaredName

    /** The number the enum document declares for this value. */
    fun toUnderlying(): UByte = when (this) {
        LOW -> 0u.toUByte()
        HIGH -> 1u.toUByte()
        CRITICAL -> 2u.toUByte()
    }

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticComposedContentSignalLevelEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of SignalLevel")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): StaticComposedContentSignalLevelEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
/** SCE Accepted Subset §2.15: a `record:Item` value that holds a composed value (docs/adr/0086). */
data class StaticComposedContentItemRecord(val id: UInt, val amount: Long, val label: String, val level: StaticComposedContentSignalLevelEnum, val due: Long?, val blob: ByteArray, val tags: List<String>) {
    init {
        com.sce.runtime.ValueBounds.text("label", label, 8)
        com.sce.runtime.ValueBounds.bytes("blob", blob, 4)
        com.sce.runtime.ValueBounds.list("tags", tags, 4) { scePath0, sceValue0 -> com.sce.runtime.ValueBounds.text(scePath0, sceValue0, 8) }
    }

    /** What a value is read back from a saved state through (`fromSaved`). */
    companion object
}
// --- State Machine (W3C SCXML) ---

class StaticComposedContentStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticComposedContentState, StaticComposedContentEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticComposedContentEvent> = setOf(
        StaticComposedContentEvent.Batch.Sent,
        StaticComposedContentEvent.Row.Listed,
    )

    override fun tracesEventData(event: StaticComposedContentEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `deliveries` datamodel variable, published (`sce:direction="out"`). */
    private var vDeliveries: UInt = 0.toUInt()

    /** What the published `deliveries` holds. */
    val deliveries: UInt get() = vDeliveries
    /** W3C SCXML 5.2: the `item_count` datamodel variable, published (`sce:direction="out"`). */
    private var vItemCount: UInt = 0.toUInt()

    /** What the published `item_count` holds. */
    val itemCount: UInt get() = vItemCount
    /** W3C SCXML 5.2: the `tag_count` datamodel variable, published (`sce:direction="out"`). */
    private var vTagCount: UInt = 0.toUInt()

    /** What the published `tag_count` holds. */
    val tagCount: UInt get() = vTagCount
    /** W3C SCXML 5.2: the `id_sum` datamodel variable, published (`sce:direction="out"`). */
    private var vIdSum: UInt = 0.toUInt()

    /** What the published `id_sum` holds. */
    val idSum: UInt get() = vIdSum
    /** W3C SCXML 5.2: the `cell_sum` datamodel variable, published (`sce:direction="out"`). */
    private var vCellSum: UInt = 0.toUInt()

    /** What the published `cell_sum` holds. */
    val cellSum: UInt get() = vCellSum
    /** W3C SCXML 5.2: the `level_count` datamodel variable, published (`sce:direction="out"`). */
    private var vLevelCount: UInt = 0.toUInt()

    /** What the published `level_count` holds. */
    val levelCount: UInt get() = vLevelCount
    /** W3C SCXML 5.2: the `late_sum` datamodel variable, published (`sce:direction="out"`). */
    private var vLateSum: UInt = 0.toUInt()

    /** What the published `late_sum` holds. */
    val lateSum: UInt get() = vLateSum
    /** W3C SCXML 5.2: the `refusals` datamodel variable, published (`sce:direction="out"`). */
    private var vRefusals: UInt = 0.toUInt()

    /** What the published `refusals` holds. */
    val refusals: UInt get() = vRefusals
    /** W3C SCXML 5.2: the `row` datamodel variable, the machine's own. */
    private var vRow: StaticComposedContentRowRecord = StaticComposedContentRowRecord(id = 7.toUInt(), tags = emptyList())
    /** W3C SCXML 5.2: the `row_id` datamodel variable, published (`sce:direction="out"`). */
    private var vRowId: UInt = 0.toUInt()

    /** What the published `row_id` holds. */
    val rowId: UInt get() = vRowId
    /** W3C SCXML 5.2: the `tag_len` datamodel variable, published (`sce:direction="out"`). */
    private var vTagLen: UInt = 0.toUInt()

    /** What the published `tag_len` holds. */
    val tagLen: UInt get() = vTagLen

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var deliveries: UInt? = null
        var itemCount: UInt? = null
        var tagCount: UInt? = null
        var idSum: UInt? = null
        var cellSum: UInt? = null
        var levelCount: UInt? = null
        var lateSum: UInt? = null
        var refusals: UInt? = null
        var rowId: UInt? = null
        var tagLen: UInt? = null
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
        vDeliveries = params.deliveries ?: (0.toUInt())
        vItemCount = params.itemCount ?: (0.toUInt())
        vTagCount = params.tagCount ?: (0.toUInt())
        vIdSum = params.idSum ?: (0.toUInt())
        vCellSum = params.cellSum ?: (0.toUInt())
        vLevelCount = params.levelCount ?: (0.toUInt())
        vLateSum = params.lateSum ?: (0.toUInt())
        vRefusals = params.refusals ?: (0.toUInt())
        vRow = StaticComposedContentRowRecord(id = 7.toUInt(), tags = emptyList())
        vRowId = params.rowId ?: (0.toUInt())
        vTagLen = params.tagLen ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val deliveries: UInt,
        val itemCount: UInt,
        val tagCount: UInt,
        val idSum: UInt,
        val cellSum: UInt,
        val levelCount: UInt,
        val lateSum: UInt,
        val refusals: UInt,
        val rowId: UInt,
        val tagLen: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticComposedContentState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        deliveries = vDeliveries,
        itemCount = vItemCount,
        tagCount = vTagCount,
        idSum = vIdSum,
        cellSum = vCellSum,
        levelCount = vLevelCount,
        lateSum = vLateSum,
        refusals = vRefusals,
        rowId = vRowId,
        tagLen = vTagLen,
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
        first = "b88c87a3b044c19c57f4f7fa074506d04138036d3b4299d8e8dc10ffd7190eb8",
        revised = "acaf8ffd8c4ee53eea663a40a4aeaa87689ae7412de9cc4ffd107c3765cdf13d",
        format2First = "b88c87a3b044c19c57f4f7fa074506d04138036d3b4299d8e8dc10ffd7190eb8",
        format2Revised = "acaf8ffd8c4ee53eea663a40a4aeaa87689ae7412de9cc4ffd107c3765cdf13d",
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
        variables += "deliveries" to SavedValues.of(vDeliveries)
        variables += "item_count" to SavedValues.of(vItemCount)
        variables += "tag_count" to SavedValues.of(vTagCount)
        variables += "id_sum" to SavedValues.of(vIdSum)
        variables += "cell_sum" to SavedValues.of(vCellSum)
        variables += "level_count" to SavedValues.of(vLevelCount)
        variables += "late_sum" to SavedValues.of(vLateSum)
        variables += "refusals" to SavedValues.of(vRefusals)
        variables += "row" to vRow.toSaved()
        variables += "row_id" to SavedValues.of(vRowId)
        variables += "tag_len" to SavedValues.of(vTagLen)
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
        vDeliveries = SavedValues.uint32(savedGrown.variable("deliveries"), "deliveries")
        vItemCount = SavedValues.uint32(savedGrown.variable("item_count"), "item_count")
        vTagCount = SavedValues.uint32(savedGrown.variable("tag_count"), "tag_count")
        vIdSum = SavedValues.uint32(savedGrown.variable("id_sum"), "id_sum")
        vCellSum = SavedValues.uint32(savedGrown.variable("cell_sum"), "cell_sum")
        vLevelCount = SavedValues.uint32(savedGrown.variable("level_count"), "level_count")
        vLateSum = SavedValues.uint32(savedGrown.variable("late_sum"), "late_sum")
        vRefusals = SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
        vRow = StaticComposedContentRowRecord.fromSaved(savedGrown.variable("row"), "row")
        vRowId = SavedValues.uint32(savedGrown.variable("row_id"), "row_id")
        vTagLen = SavedValues.uint32(savedGrown.variable("tag_len"), "tag_len")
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
        SavedValues.uint32(savedGrown.variable("deliveries"), "deliveries")
        SavedValues.uint32(savedGrown.variable("item_count"), "item_count")
        SavedValues.uint32(savedGrown.variable("tag_count"), "tag_count")
        SavedValues.uint32(savedGrown.variable("id_sum"), "id_sum")
        SavedValues.uint32(savedGrown.variable("cell_sum"), "cell_sum")
        SavedValues.uint32(savedGrown.variable("level_count"), "level_count")
        SavedValues.uint32(savedGrown.variable("late_sum"), "late_sum")
        SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
        StaticComposedContentRowRecord.fromSaved(savedGrown.variable("row"), "row")
        SavedValues.uint32(savedGrown.variable("row_id"), "row_id")
        SavedValues.uint32(savedGrown.variable("tag_len"), "tag_len")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingBatchSentPayload: StaticComposedContentBatchSentPayload? = null
    private var pendingRowListedPayload: StaticComposedContentRowListedPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticComposedContentEvent, metadata: EventMetadata) {
        pendingBatchSentPayload = null
        pendingRowListedPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticComposedContentBatchSentPayload -> pendingBatchSentPayload = tp
            is StaticComposedContentRowListedPayload -> pendingRowListedPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticComposedContentEvent.Batch.Sent) {
                    val fields = EventPayload.decode(metadata.data, "{\"late\":[]}")
                    pendingBatchSentPayload = StaticComposedContentBatchSentPayload(fields.field("items").let { it.list(3) { it.record(null) { StaticComposedContentItemRecord(id = it.field("id").let { it.uint32() }, amount = it.field("amount").let { it.int64() }, label = it.field("label").let { it.string(8) }, level = it.field("level").let { when (val sceName = it.name()) { "low" -> StaticComposedContentSignalLevelEnum.LOW; "high" -> StaticComposedContentSignalLevelEnum.HIGH; "critical" -> StaticComposedContentSignalLevelEnum.CRITICAL; else -> throw it.unknownVariant(sceName, "SignalLevel") } }, due = it.field("due").let { it.optional { it.int64() } }, blob = it.field("blob").let { it.bytes(4) }, tags = it.field("tags").let { it.list(4) { it.string(8) } }) } } }, fields.field("grid").let { it.list(2) { it.list(2) { it.uint8() } } }, fields.field("levels").let { it.list(2) { when (val sceName = it.name()) { "low" -> StaticComposedContentSignalLevelEnum.LOW; "high" -> StaticComposedContentSignalLevelEnum.HIGH; "critical" -> StaticComposedContentSignalLevelEnum.CRITICAL; else -> throw it.unknownVariant(sceName, "SignalLevel") } } }, fields.field("maybe").let { it.list(2) { it.optional { it.uint16() } } }, fields.field("spare").let { it.optional { it.list(2) { it.uint8() } } }, fields.field("note").let { it.string(4) }, fields.field("late").let { it.list(2) { it.uint8() } })
                } else if (event == StaticComposedContentEvent.Row.Listed) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingRowListedPayload = StaticComposedContentRowListedPayload(fields.field("id").let { it.uint32() }, fields.field("tags").let { it.list(2) { it.uint16() } })
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `batch.sent` — binds the event name and the payload field values in one call.
    fun raiseBatchSent(items: List<StaticComposedContentItemRecord>, grid: List<List<UByte>>, levels: List<StaticComposedContentSignalLevelEnum>, maybe: List<UShort?>, spare: List<UByte>?, note: String, late: List<UByte>) {
        val scePayload = StaticComposedContentBatchSentPayload(items, grid, levels, maybe, spare, note, late)
        send(
            StaticComposedContentEvent.Batch.Sent,
            EventMetadata(
                type = "external",
                typedPayload = scePayload,
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = com.sce.runtime.EventPayload.recordJson(mapOf<String, Any?>("items" to com.sce.runtime.EventPayload.listJson(scePayload.items) { com.sce.runtime.EventPayload.recordJson(mapOf<String, Any?>("id" to com.sce.runtime.EventPayload.valueJson(it.id), "amount" to com.sce.runtime.EventPayload.valueJson(it.amount), "label" to com.sce.runtime.EventPayload.valueJson(it.label), "level" to com.sce.runtime.EventPayload.valueJson(it.level.declaredName), "due" to (it.due?.let { com.sce.runtime.EventPayload.valueJson(it) } ?: com.sce.runtime.EventPayload.valueJson(null)), "blob" to com.sce.runtime.EventPayload.valueJson(it.blob), "tags" to com.sce.runtime.EventPayload.listJson(it.tags) { com.sce.runtime.EventPayload.valueJson(it) })) }, "grid" to com.sce.runtime.EventPayload.listJson(scePayload.grid) { com.sce.runtime.EventPayload.listJson(it) { com.sce.runtime.EventPayload.valueJson(it) } }, "levels" to com.sce.runtime.EventPayload.listJson(scePayload.levels) { com.sce.runtime.EventPayload.valueJson(it.declaredName) }, "maybe" to com.sce.runtime.EventPayload.listJson(scePayload.maybe) { (it?.let { com.sce.runtime.EventPayload.valueJson(it) } ?: com.sce.runtime.EventPayload.valueJson(null)) }, "spare" to (scePayload.spare?.let { com.sce.runtime.EventPayload.listJson(it) { com.sce.runtime.EventPayload.valueJson(it) } } ?: com.sce.runtime.EventPayload.valueJson(null)), "note" to com.sce.runtime.EventPayload.valueJson(scePayload.note), "late" to com.sce.runtime.EventPayload.listJson(scePayload.late) { com.sce.runtime.EventPayload.valueJson(it) })).json
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `row.listed` — binds the event name and the payload field values in one call.
    fun raiseRowListed(id: UInt, tags: List<UShort>) {
        val scePayload = StaticComposedContentRowListedPayload(id, tags)
        send(
            StaticComposedContentEvent.Row.Listed,
            EventMetadata(
                type = "external",
                typedPayload = scePayload,
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = com.sce.runtime.EventPayload.recordJson(mapOf<String, Any?>("id" to com.sce.runtime.EventPayload.valueJson(scePayload.id), "tags" to com.sce.runtime.EventPayload.listJson(scePayload.tags) { com.sce.runtime.EventPayload.valueJson(it) })).json
            )
        )
    }


    override val initialState: StaticComposedContentState = StaticComposedContentState.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticComposedContentState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticComposedContentState, HistoryId>> =
            listOf(StateTarget(StaticComposedContentState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticComposedContentState, HistoryId>(
            StaticComposedContentState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticComposedContentState, HistoryId>(
            StaticComposedContentState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticComposedContentState, HistoryId>(
            StaticComposedContentState.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticComposedContentState, HistoryId>(
            StaticComposedContentState.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 4, as the microstep reads it.
        val transitionIdleAt4 = EnabledTransition<StaticComposedContentState, HistoryId>(
            StaticComposedContentState.Idle,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticComposedContentState? = when (stateId) {
        "idle" -> StaticComposedContentState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticComposedContentState): String = when (state) {
        is StaticComposedContentState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticComposedContentState): Int = when (state) {
        is StaticComposedContentState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticComposedContentEvent? = when (name) {
        "batch.sent" -> StaticComposedContentEvent.Batch.Sent
        "error.execution" -> StaticComposedContentEvent.Error.Execution
        "row.listed" -> StaticComposedContentEvent.Row.Listed
        "row.send" -> StaticComposedContentEvent.Row.Send
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticComposedContentEvent): String? = when (event) {
        is StaticComposedContentEvent.Batch.Sent -> "batch.sent"
        is StaticComposedContentEvent.Error.Execution -> "error.execution"
        is StaticComposedContentEvent.Row.Listed -> "row.listed"
        is StaticComposedContentEvent.Row.Send -> "row.send"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticComposedContentState, event: StaticComposedContentEvent?): EnabledTransition<StaticComposedContentState, HistoryId>? = when (state) {
        is StaticComposedContentState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticComposedContentState, event: StaticComposedContentEvent?): EnabledTransition<StaticComposedContentState, HistoryId>? = when {
        event is StaticComposedContentEvent.Batch.Sent && vDeliveries == 0.toUInt() -> TransitionsPart0.transitionIdleAt0
        event is StaticComposedContentEvent.Batch.Sent -> TransitionsPart0.transitionIdleAt1
        event is StaticComposedContentEvent.Row.Send -> TransitionsPart0.transitionIdleAt2
        event is StaticComposedContentEvent.Row.Listed -> TransitionsPart0.transitionIdleAt3
        event is StaticComposedContentEvent.Error.Execution -> TransitionsPart0.transitionIdleAt4
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_composed_content.scxml:26 :: _machine
    override fun onEntry(state: StaticComposedContentState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticComposedContentState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_composed_content.scxml:51 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_composed_content.scxml:26 :: _machine
    override fun onExit(state: StaticComposedContentState) {
        when (state) {
            is StaticComposedContentState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_composed_content.scxml:51 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_composed_content.scxml:26 :: _machine
    override fun executeTransitionContent(source: StaticComposedContentState, transitionIndex: Int) {
        when (source) {
            is StaticComposedContentState.Idle -> transitionContentOfIdle(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: static_composed_content.scxml:53 :: idle :: _transition_0
                if (pendingBatchSentPayload == null) {
                    return
                }

            vDeliveries = 1.toUInt()


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "items", pendingBatchSentPayload!!.items.map { mapOf<String, Any?>("id" to it.id.toLong(), "amount" to it.amount.toString(), "label" to it.label, "level" to it.level.declaredName, "due" to it.due?.let { it.toString() }, "blob" to com.sce.runtime.EventPayload.bytesAsText(it.blob), "tags" to it.tags.map { it }) })

            putParam(sendPayload, "grid", pendingBatchSentPayload!!.grid.map { it.map { it.toLong() } })

            putParam(sendPayload, "levels", pendingBatchSentPayload!!.levels.map { it.declaredName })

            putParam(sendPayload, "maybe", pendingBatchSentPayload!!.maybe.map { it?.let { it.toLong() } })

            putParam(sendPayload, "spare", pendingBatchSentPayload!!.spare?.let { it.map { it.toLong() } })

            putParam(sendPayload, "note", pendingBatchSentPayload!!.note)

            putParam(sendPayload, "late", pendingBatchSentPayload!!.late.map { it.toLong() })

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 5.10: an internal send carries `_event.data` just as an
            // external one does.
            raiseInternal(StaticComposedContentEvent.Batch.Sent, EventMetadata.internal(sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_composed_content.scxml:60 :: idle :: _transition_1
                if (pendingBatchSentPayload == null) {
                    return
                }

            if (try { vDeliveries = com.sce.forge.runtime.SceChecked.add(vDeliveries, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticComposedContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='deliveries'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vItemCount = pendingBatchSentPayload!!.items.size.toUInt()

            vLevelCount = pendingBatchSentPayload!!.levels.size.toUInt()


            for ((sce_position_of_i, each) in pendingBatchSentPayload!!.items.withIndex()) {
                @Suppress("UNUSED_VARIABLE") val i = sce_position_of_i.toUInt()

            if (try { vTagCount = com.sce.forge.runtime.SceChecked.add(vTagCount, each.tags.size.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticComposedContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='tag_count'>: an integer operation overflowed or failed"); true }) {
                return
            }

            if (try { vIdSum = com.sce.forge.runtime.SceChecked.add(vIdSum, com.sce.forge.runtime.SceChecked.at(pendingBatchSentPayload!!.items, i.toLong()).id); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticComposedContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='id_sum'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }


            for (cells in pendingBatchSentPayload!!.grid) {


            for (n in cells) {

            if (try { vCellSum = com.sce.forge.runtime.SceChecked.add(vCellSum, n.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticComposedContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='cell_sum'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }
            }


            for (value in pendingBatchSentPayload!!.late) {

            if (try { vLateSum = com.sce.forge.runtime.SceChecked.add(vLateSum, value.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticComposedContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='late_sum'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_composed_content.scxml:78 :: idle :: _transition_2


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "id", (vRow.id).toLong())

            putParam(sendPayload, "tags", vRow.tags.map { it.toLong() })

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 5.10: an internal send carries `_event.data` just as an
            // external one does.
            raiseInternal(StaticComposedContentEvent.Row.Listed, EventMetadata.internal(sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_composed_content.scxml:83 :: idle :: _transition_3
                if (pendingRowListedPayload == null) {
                    return
                }

            vRowId = pendingRowListedPayload!!.id

            vTagLen = pendingRowListedPayload!!.tags.size.toUInt()
    }

    private fun transitionContentOfIdleAt4() {
                // SCE-MAP: static_composed_content.scxml:89 :: idle :: _transition_4

            if (try { vRefusals = com.sce.forge.runtime.SceChecked.add(vRefusals, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticComposedContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='refusals'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
