// SCE-GENERATED — DO NOT EDIT
// source-hash: 975977e07f07ad5b09495b583e9598feedc4d6342be4cc7ddc28c80e6d4415cc
// source: static_record_list_fields.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_record_list_fields.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_record_list_fields.scxml:12 :: _machine

package com.sce.integration.static_datamodel.static_record_list_fields

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticRecordListFieldsState : State {
    data object Waiting : StaticRecordListFieldsState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticRecordListFieldsEvent : Event {
    sealed interface Shipment : StaticRecordListFieldsEvent {
        data object Packed : Shipment
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticRecordListFieldsPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticRecordListFieldsShipmentPackedPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `shipment.packed`. Consumers inject it via the `raiseShipmentPacked` seam
// on the machine — they never name this class directly.
data class StaticRecordListFieldsShipmentPackedPayload(val code: ByteArray, val label: String, val tags: List<String>, val weight: UInt, val due: ULong?) {
    init {
        com.sce.runtime.ValueBounds.bytes("code", code, 4)
        com.sce.runtime.ValueBounds.text("label", label, 16)
        com.sce.runtime.ValueBounds.list("tags", tags, 4) { scePath0, sceValue0 -> com.sce.runtime.ValueBounds.text(scePath0, sceValue0, 8) }
    }
}


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: a `record:Shipment` value that holds a composed value (docs/adr/0086). */
data class StaticRecordListFieldsShipmentRecord(val code: ByteArray, val label: String, val tags: List<String>, val weight: UInt, val due: ULong?) {
    init {
        com.sce.runtime.ValueBounds.bytes("code", code, 4)
        com.sce.runtime.ValueBounds.text("label", label, 16)
        com.sce.runtime.ValueBounds.list("tags", tags, 4) { scePath0, sceValue0 -> com.sce.runtime.ValueBounds.text(scePath0, sceValue0, 8) }
    }

    /** What a value is read back from a saved state through (`fromSaved`). */
    companion object
}
/** This value as a saved state writes it. */
fun StaticRecordListFieldsShipmentRecord.toSaved(): Any = linkedMapOf<String, Any?>("code" to SavedValues.of(this.code), "label" to SavedValues.of(this.label), "tags" to SavedValues.list(this.tags) { sceSaved0 -> SavedValues.of(sceSaved0) }, "weight" to SavedValues.of(this.weight), "due" to SavedValues.optional(this.due) { sceSaved0 -> SavedValues.of(sceSaved0) })

/** The value a saved state holds, refused unless it is one. */
fun StaticRecordListFieldsShipmentRecord.Companion.fromSaved(value: Any?, what: String): StaticRecordListFieldsShipmentRecord = StaticRecordListFieldsShipmentRecord(code = SavedValues.bytes(SavedValues.field(value, what, "code"), "$what.code", 4), label = SavedValues.string(SavedValues.field(value, what, "label"), "$what.label", 16), tags = SavedValues.list(SavedValues.field(value, what, "tags"), "$what.tags", 4) { sceSaved0, sceWhat0 -> SavedValues.string(sceSaved0, sceWhat0, 8) }, weight = SavedValues.uint32(SavedValues.field(value, what, "weight"), "$what.weight"), due = SavedValues.optional(SavedValues.field(value, what, "due"), "$what.due") { sceSaved0, sceWhat0 -> SavedValues.uint64(sceSaved0, sceWhat0) })
// --- State Machine (W3C SCXML) ---

class StaticRecordListFieldsStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticRecordListFieldsState, StaticRecordListFieldsEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticRecordListFieldsEvent> = setOf(
        StaticRecordListFieldsEvent.Shipment.Packed,
    )

    override fun tracesEventData(event: StaticRecordListFieldsEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `last` datamodel variable, published (`sce:direction="out"`). */
    private var vLast: StaticRecordListFieldsShipmentRecord = StaticRecordListFieldsShipmentRecord(code = "".toByteArray(), label = "", tags = emptyList(), weight = 0.toUInt(), due = null)

    /** What the published `last` holds. */
    val last: StaticRecordListFieldsShipmentRecord get() = vLast
    /** W3C SCXML 5.2: the `weighed` datamodel variable, published (`sce:direction="out"`). */
    private var vWeighed: UInt = 0.toUInt()

    /** What the published `weighed` holds. */
    val weighed: UInt get() = vWeighed

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var weighed: UInt? = null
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
        vLast = StaticRecordListFieldsShipmentRecord(code = "".toByteArray(), label = "", tags = emptyList(), weight = 0.toUInt(), due = null)
        vWeighed = params.weighed ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val last: StaticRecordListFieldsShipmentRecord,
        val weighed: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticRecordListFieldsState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        last = vLast,
        weighed = vWeighed,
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
        first = "79e5f74bf9be18a9d2c3c76fef701c696070cd56455016c82a10732272d3a3c6",
        revised = "14542cf8cbf63f896361d2ff017f139ab1159f1befac41627995275e5a9a8dd6",
        format2First = "79e5f74bf9be18a9d2c3c76fef701c696070cd56455016c82a10732272d3a3c6",
        format2Revised = "14542cf8cbf63f896361d2ff017f139ab1159f1befac41627995275e5a9a8dd6",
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
        variables += "last" to vLast.toSaved()
        variables += "weighed" to SavedValues.of(vWeighed)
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
        vLast = StaticRecordListFieldsShipmentRecord.fromSaved(savedGrown.variable("last"), "last")
        vWeighed = SavedValues.uint32(savedGrown.variable("weighed"), "weighed")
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
        StaticRecordListFieldsShipmentRecord.fromSaved(savedGrown.variable("last"), "last")
        SavedValues.uint32(savedGrown.variable("weighed"), "weighed")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingShipmentPackedPayload: StaticRecordListFieldsShipmentPackedPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticRecordListFieldsEvent, metadata: EventMetadata) {
        pendingShipmentPackedPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticRecordListFieldsShipmentPackedPayload -> pendingShipmentPackedPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticRecordListFieldsEvent.Shipment.Packed) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingShipmentPackedPayload = StaticRecordListFieldsShipmentPackedPayload(fields.field("code").let { it.bytes(4) }, fields.field("label").let { it.string(16) }, fields.field("tags").let { it.list(4) { it.string(8) } }, fields.field("weight").let { it.uint32() }, fields.field("due").let { it.optional { it.uint64() } })
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `shipment.packed` — binds the event name and the payload field values in one call.
    fun raiseShipmentPacked(code: ByteArray, label: String, tags: List<String>, weight: UInt, due: ULong?) {
        val scePayload = StaticRecordListFieldsShipmentPackedPayload(code, label, tags, weight, due)
        send(
            StaticRecordListFieldsEvent.Shipment.Packed,
            EventMetadata(
                type = "external",
                typedPayload = scePayload,
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = com.sce.runtime.EventPayload.recordJson(mapOf<String, Any?>("code" to com.sce.runtime.EventPayload.valueJson(scePayload.code), "label" to com.sce.runtime.EventPayload.valueJson(scePayload.label), "tags" to com.sce.runtime.EventPayload.listJson(scePayload.tags) { com.sce.runtime.EventPayload.valueJson(it) }, "weight" to com.sce.runtime.EventPayload.valueJson(scePayload.weight), "due" to (scePayload.due?.let { com.sce.runtime.EventPayload.valueJson(it) } ?: com.sce.runtime.EventPayload.valueJson(null)))).json
            )
        )
    }


    override val initialState: StaticRecordListFieldsState = StaticRecordListFieldsState.Waiting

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
    override val documentInitialTargets: List<EntryTarget<StaticRecordListFieldsState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticRecordListFieldsState, HistoryId>> =
            listOf(StateTarget(StaticRecordListFieldsState.Waiting))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: waiting's transition 0, as the microstep reads it.
        val transitionWaitingAt0 = EnabledTransition<StaticRecordListFieldsState, HistoryId>(
            StaticRecordListFieldsState.Waiting,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticRecordListFieldsState? = when (stateId) {
        "waiting" -> StaticRecordListFieldsState.Waiting
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticRecordListFieldsState): String = when (state) {
        is StaticRecordListFieldsState.Waiting -> "waiting"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticRecordListFieldsState): Int = when (state) {
        is StaticRecordListFieldsState.Waiting -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticRecordListFieldsEvent? = when (name) {
        "shipment.packed" -> StaticRecordListFieldsEvent.Shipment.Packed
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticRecordListFieldsEvent): String? = when (event) {
        is StaticRecordListFieldsEvent.Shipment.Packed -> "shipment.packed"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticRecordListFieldsState, event: StaticRecordListFieldsEvent?): EnabledTransition<StaticRecordListFieldsState, HistoryId>? = when (state) {
        is StaticRecordListFieldsState.Waiting -> firstEnabledTransitionOfWaiting(state, event)
    }


    // waiting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWaiting(state: StaticRecordListFieldsState, event: StaticRecordListFieldsEvent?): EnabledTransition<StaticRecordListFieldsState, HistoryId>? = when {
        event is StaticRecordListFieldsEvent.Shipment.Packed -> TransitionsPart0.transitionWaitingAt0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_record_list_fields.scxml:12 :: _machine
    override fun onEntry(state: StaticRecordListFieldsState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticRecordListFieldsState.Waiting -> onEntryOfWaiting()
        }
    }


    private fun onEntryOfWaiting() {
                // SCE-MAP: static_record_list_fields.scxml:24 :: waiting :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_record_list_fields.scxml:12 :: _machine
    override fun onExit(state: StaticRecordListFieldsState) {
        when (state) {
            is StaticRecordListFieldsState.Waiting -> onExitOfWaiting()
        }
    }


    private fun onExitOfWaiting() {
                // SCE-MAP: static_record_list_fields.scxml:24 :: waiting :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_record_list_fields.scxml:12 :: _machine
    override fun executeTransitionContent(source: StaticRecordListFieldsState, transitionIndex: Int) {
        when (source) {
            is StaticRecordListFieldsState.Waiting -> transitionContentOfWaiting(transitionIndex)
        }
    }


    // The content of `waiting`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfWaiting(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfWaitingAt0()
            else -> {}
        }
    }


    private fun transitionContentOfWaitingAt0() {
                // SCE-MAP: static_record_list_fields.scxml:25 :: waiting :: _transition_0
                if (pendingShipmentPackedPayload == null) {
                    return
                }

            if (try { vLast = vLast.copy(code = com.sce.forge.runtime.SceChecked.bounded(pendingShipmentPackedPayload!!.code, 4)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }

            vLast = vLast.copy(label = pendingShipmentPackedPayload!!.label)

            vLast = vLast.copy(tags = pendingShipmentPackedPayload!!.tags)

            vLast = vLast.copy(weight = pendingShipmentPackedPayload!!.weight)

            vLast = vLast.copy(due = pendingShipmentPackedPayload!!.due)

            vWeighed = vLast.weight
    }
}
