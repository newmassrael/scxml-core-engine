// SCE-GENERATED — DO NOT EDIT
// source-hash: e589bef0ca3e15750cfad00a44e69f0ee452a1fb67ade0a1759c81c0644d7fbf
// source: static_invoke_channels.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_invoke_channels.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_invoke_channels.scxml:42 :: _machine

package com.sce.integration.static_datamodel.static_invoke_channels

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticInvokeChannelsState : State {
    data object Parked : StaticInvokeChannelsState
    data object Repairing : StaticInvokeChannelsState
    data object Steady : StaticInvokeChannelsState
    data object Watching : StaticInvokeChannelsState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticInvokeChannelsEvent : Event {
    sealed interface Camera : StaticInvokeChannelsEvent {
        data object Link : Camera
    }
    sealed interface Channel : StaticInvokeChannelsEvent {
        data object Lost : Channel
        data object Restored : Channel
    }
    sealed interface Done : StaticInvokeChannelsEvent {
        sealed interface Invoke : Done {
            data object Self : Invoke
            data object Cam0 : Invoke
            data object Cam1 : Invoke
            data object Cam2 : Invoke
            data object Cam3 : Invoke
        }
    }
    sealed interface Error : StaticInvokeChannelsEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Fault : StaticInvokeChannelsEvent
    data object Park : StaticInvokeChannelsEvent
    data object Ready : StaticInvokeChannelsEvent
    data object Recover : StaticInvokeChannelsEvent
    data object Unpark : StaticInvokeChannelsEvent
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticInvokeChannelsPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticInvokeChannelsCameraLinkPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `camera.link`. Consumers inject it via the `raiseCameraLink` seam
// on the machine — they never name this class directly.
data class StaticInvokeChannelsCameraLinkPayload(val camera: UByte, val up: Boolean)

// StaticInvokeChannelsChannelLostPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `channel.lost`. Consumers inject it via the `raiseChannelLost` seam
// on the machine — they never name this class directly.
data class StaticInvokeChannelsChannelLostPayload(val camera: UByte)

// StaticInvokeChannelsChannelRestoredPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `channel.restored`. Consumers inject it via the `raiseChannelRestored` seam
// on the machine — they never name this class directly.
data class StaticInvokeChannelsChannelRestoredPayload(val camera: UByte)


// --- State Machine (W3C SCXML) ---

class StaticInvokeChannelsStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticInvokeChannelsState, StaticInvokeChannelsEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticInvokeChannelsEvent> = setOf(
        StaticInvokeChannelsEvent.Camera.Link,
        StaticInvokeChannelsEvent.Channel.Lost,
        StaticInvokeChannelsEvent.Channel.Restored,
    )

    override fun tracesEventData(event: StaticInvokeChannelsEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `mending` datamodel variable, published (`sce:direction="out"`). */
    private var vMending: UByte = 0.toUByte()

    /** What the published `mending` holds. */
    val mending: UByte get() = vMending
    /** W3C SCXML 5.2: the `mended` datamodel variable, published (`sce:direction="out"`). */
    private var vMended: UByte = 0.toUByte()

    /** What the published `mended` holds. */
    val mended: UByte get() = vMended
    /** W3C SCXML 5.2: the `queued` datamodel variable, published (`sce:direction="out"`). */
    private var vQueued: UByte = 0.toUByte()

    /** What the published `queued` holds. */
    val queued: UByte get() = vQueued
    /** W3C SCXML 5.2: the `grants` datamodel variable, published (`sce:direction="out"`). */
    private var vGrants: UInt = 0.toUInt()

    /** What the published `grants` holds. */
    val grants: UInt get() = vGrants
    /** W3C SCXML 5.2: the `mends` datamodel variable, published (`sce:direction="out"`). */
    private var vMends: UInt = 0.toUInt()

    /** What the published `mends` holds. */
    val mends: UInt get() = vMends
    /** W3C SCXML 5.2: the `retired` datamodel variable, published (`sce:direction="out"`). */
    private var vRetired: UByte = 0.toUByte()

    /** What the published `retired` holds. */
    val retired: UByte get() = vRetired
    /** W3C SCXML 5.2: the `asked0` datamodel variable, the machine's own. */
    private var vAsked0: Boolean = false
    /** W3C SCXML 5.2: the `asked1` datamodel variable, the machine's own. */
    private var vAsked1: Boolean = false
    /** W3C SCXML 5.2: the `asked2` datamodel variable, the machine's own. */
    private var vAsked2: Boolean = false
    /** W3C SCXML 5.2: the `asked3` datamodel variable, the machine's own. */
    private var vAsked3: Boolean = false

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var mending: UByte? = null
        var mended: UByte? = null
        var queued: UByte? = null
        var grants: UInt? = null
        var mends: UInt? = null
        var retired: UByte? = null
        var asked0: Boolean? = null
        var asked1: Boolean? = null
        var asked2: Boolean? = null
        var asked3: Boolean? = null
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
        vMending = params.mending ?: (0.toUByte())
        vMended = params.mended ?: (0.toUByte())
        vQueued = params.queued ?: (0.toUByte())
        vGrants = params.grants ?: (0.toUInt())
        vMends = params.mends ?: (0.toUInt())
        vRetired = params.retired ?: (0.toUByte())
        vAsked0 = params.asked0 ?: (false)
        vAsked1 = params.asked1 ?: (false)
        vAsked2 = params.asked2 ?: (false)
        vAsked3 = params.asked3 ?: (false)
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val mending: UByte,
        val mended: UByte,
        val queued: UByte,
        val grants: UInt,
        val mends: UInt,
        val retired: UByte,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticInvokeChannelsState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        mending = vMending,
        mended = vMended,
        queued = vQueued,
        grants = vGrants,
        mends = vMends,
        retired = vRetired,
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
        first = "473432804f02b5a24870a839edc13c4eeed276ba36e3c3174b8515a59adfbf37",
        revised = "7113092cafb1c44efeaf834d8b92cf8725c6f33cf692585b877562615f89f786",
        format2First = "473432804f02b5a24870a839edc13c4eeed276ba36e3c3174b8515a59adfbf37",
        format2Revised = "7113092cafb1c44efeaf834d8b92cf8725c6f33cf692585b877562615f89f786",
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
        variables += "mending" to SavedValues.of(vMending)
        variables += "mended" to SavedValues.of(vMended)
        variables += "queued" to SavedValues.of(vQueued)
        variables += "grants" to SavedValues.of(vGrants)
        variables += "mends" to SavedValues.of(vMends)
        variables += "retired" to SavedValues.of(vRetired)
        variables += "asked0" to SavedValues.of(vAsked0)
        variables += "asked1" to SavedValues.of(vAsked1)
        variables += "asked2" to SavedValues.of(vAsked2)
        variables += "asked3" to SavedValues.of(vAsked3)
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
        vMending = SavedValues.uint8(savedGrown.variable("mending"), "mending")
        vMended = SavedValues.uint8(savedGrown.variable("mended"), "mended")
        vQueued = SavedValues.uint8(savedGrown.variable("queued"), "queued")
        vGrants = SavedValues.uint32(savedGrown.variable("grants"), "grants")
        vMends = SavedValues.uint32(savedGrown.variable("mends"), "mends")
        vRetired = SavedValues.uint8(savedGrown.variable("retired"), "retired")
        vAsked0 = SavedValues.bool(savedGrown.variable("asked0"), "asked0")
        vAsked1 = SavedValues.bool(savedGrown.variable("asked1"), "asked1")
        vAsked2 = SavedValues.bool(savedGrown.variable("asked2"), "asked2")
        vAsked3 = SavedValues.bool(savedGrown.variable("asked3"), "asked3")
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
        SavedValues.uint8(savedGrown.variable("mending"), "mending")
        SavedValues.uint8(savedGrown.variable("mended"), "mended")
        SavedValues.uint8(savedGrown.variable("queued"), "queued")
        SavedValues.uint32(savedGrown.variable("grants"), "grants")
        SavedValues.uint32(savedGrown.variable("mends"), "mends")
        SavedValues.uint8(savedGrown.variable("retired"), "retired")
        SavedValues.bool(savedGrown.variable("asked0"), "asked0")
        SavedValues.bool(savedGrown.variable("asked1"), "asked1")
        SavedValues.bool(savedGrown.variable("asked2"), "asked2")
        SavedValues.bool(savedGrown.variable("asked3"), "asked3")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // §scxml-6.4: a saved state names the `<invoke>`s whose child is running,
    // and a restore starts each again from its beginning. This document saves
    // only when every invoke is a static child session, a hybrid one among
    // declared candidates, or one a declared host invoker serves.
    override val staticInvokes: List<Pair<String, StaticInvokeChannelsState>> = listOf(
        "cam0" to StaticInvokeChannelsState.Watching,
        "cam1" to StaticInvokeChannelsState.Watching,
        "cam2" to StaticInvokeChannelsState.Watching,
        "cam3" to StaticInvokeChannelsState.Watching,
    )

    override fun restartInvoke(invokeId: String, state: StaticInvokeChannelsState) = deferStaticInvoke(invokeId, state)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingCameraLinkPayload: StaticInvokeChannelsCameraLinkPayload? = null
    private var pendingChannelLostPayload: StaticInvokeChannelsChannelLostPayload? = null
    private var pendingChannelRestoredPayload: StaticInvokeChannelsChannelRestoredPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticInvokeChannelsEvent, metadata: EventMetadata) {
        pendingCameraLinkPayload = null
        pendingChannelLostPayload = null
        pendingChannelRestoredPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticInvokeChannelsCameraLinkPayload -> pendingCameraLinkPayload = tp
            is StaticInvokeChannelsChannelLostPayload -> pendingChannelLostPayload = tp
            is StaticInvokeChannelsChannelRestoredPayload -> pendingChannelRestoredPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticInvokeChannelsEvent.Camera.Link) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingCameraLinkPayload = StaticInvokeChannelsCameraLinkPayload(fields.uint8("camera"), fields.boolean("up"))
                } else if (event == StaticInvokeChannelsEvent.Channel.Lost) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingChannelLostPayload = StaticInvokeChannelsChannelLostPayload(fields.uint8("camera"))
                } else if (event == StaticInvokeChannelsEvent.Channel.Restored) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingChannelRestoredPayload = StaticInvokeChannelsChannelRestoredPayload(fields.uint8("camera"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `camera.link` — binds the event name and the payload field values in one call.
    fun raiseCameraLink(camera: UByte, up: Boolean) {
        send(
            StaticInvokeChannelsEvent.Camera.Link,
            EventMetadata(
                type = "external",
                typedPayload = StaticInvokeChannelsCameraLinkPayload(camera, up),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("camera" to camera, "up" to up))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `channel.lost` — binds the event name and the payload field values in one call.
    fun raiseChannelLost(camera: UByte) {
        send(
            StaticInvokeChannelsEvent.Channel.Lost,
            EventMetadata(
                type = "external",
                typedPayload = StaticInvokeChannelsChannelLostPayload(camera),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("camera" to camera))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `channel.restored` — binds the event name and the payload field values in one call.
    fun raiseChannelRestored(camera: UByte) {
        send(
            StaticInvokeChannelsEvent.Channel.Restored,
            EventMetadata(
                type = "external",
                typedPayload = StaticInvokeChannelsChannelRestoredPayload(camera),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("camera" to camera))
            )
        )
    }


    override val initialState: StaticInvokeChannelsState = StaticInvokeChannelsState.Steady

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

    // W3C SCXML 3.3: State hierarchy parent mapping
    override fun parentOf(state: StaticInvokeChannelsState): StaticInvokeChannelsState? = when (state) {
        is StaticInvokeChannelsState.Repairing -> StaticInvokeChannelsState.Watching
        is StaticInvokeChannelsState.Steady -> StaticInvokeChannelsState.Watching
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: StaticInvokeChannelsState): Boolean = when (state) {
        is StaticInvokeChannelsState.Watching -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: StaticInvokeChannelsState): List<StaticInvokeChannelsState> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: StaticInvokeChannelsState): List<EntryTarget<StaticInvokeChannelsState, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticInvokeChannelsState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val childStates: Map<StaticInvokeChannelsState, List<StaticInvokeChannelsState>> = LinkedHashMap<StaticInvokeChannelsState, List<StaticInvokeChannelsState>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<StaticInvokeChannelsState, List<StaticInvokeChannelsState>>) {
            table[StaticInvokeChannelsState.Watching] = listOf(StaticInvokeChannelsState.Steady, StaticInvokeChannelsState.Repairing)
        }


        val initialTargets: Map<StaticInvokeChannelsState, List<EntryTarget<StaticInvokeChannelsState, HistoryId>>> = LinkedHashMap<StaticInvokeChannelsState, List<EntryTarget<StaticInvokeChannelsState, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<StaticInvokeChannelsState, List<EntryTarget<StaticInvokeChannelsState, HistoryId>>>) {
            table[StaticInvokeChannelsState.Watching] = listOf(StateTarget(StaticInvokeChannelsState.Steady))
        }


        val documentInitialTargetList: List<EntryTarget<StaticInvokeChannelsState, HistoryId>> =
            listOf(StateTarget(StaticInvokeChannelsState.Watching))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: parked's transition 0, as the microstep reads it.
        val transitionParkedAt0 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Parked,
            listOf(StateTarget(StaticInvokeChannelsState.Watching)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: repairing's transition 0, as the microstep reads it.
        val transitionRepairingAt0 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Repairing,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: repairing's transition 1, as the microstep reads it.
        val transitionRepairingAt1 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Repairing,
            listOf(StateTarget(StaticInvokeChannelsState.Repairing)),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: repairing's transition 2, as the microstep reads it.
        val transitionRepairingAt2 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Repairing,
            listOf(StateTarget(StaticInvokeChannelsState.Repairing)),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: repairing's transition 3, as the microstep reads it.
        val transitionRepairingAt3 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Repairing,
            listOf(StateTarget(StaticInvokeChannelsState.Repairing)),
            3,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: repairing's transition 4, as the microstep reads it.
        val transitionRepairingAt4 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Repairing,
            listOf(StateTarget(StaticInvokeChannelsState.Repairing)),
            4,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: repairing's transition 5, as the microstep reads it.
        val transitionRepairingAt5 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Repairing,
            listOf(StateTarget(StaticInvokeChannelsState.Steady)),
            5,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: steady's transition 0, as the microstep reads it.
        val transitionSteadyAt0 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Steady,
            listOf(StateTarget(StaticInvokeChannelsState.Repairing)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: watching's transition 0, as the microstep reads it.
        val transitionWatchingAt0 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Watching,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: watching's transition 1, as the microstep reads it.
        val transitionWatchingAt1 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Watching,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: watching's transition 2, as the microstep reads it.
        val transitionWatchingAt2 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Watching,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: watching's transition 3, as the microstep reads it.
        val transitionWatchingAt3 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Watching,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: watching's transition 4, as the microstep reads it.
        val transitionWatchingAt4 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Watching,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: watching's transition 5, as the microstep reads it.
        val transitionWatchingAt5 = EnabledTransition<StaticInvokeChannelsState, HistoryId>(
            StaticInvokeChannelsState.Watching,
            listOf(StateTarget(StaticInvokeChannelsState.Parked)),
            5,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticInvokeChannelsState? = when (stateId) {
        "parked" -> StaticInvokeChannelsState.Parked
        "repairing" -> StaticInvokeChannelsState.Repairing
        "steady" -> StaticInvokeChannelsState.Steady
        "watching" -> StaticInvokeChannelsState.Watching
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticInvokeChannelsState): String = when (state) {
        is StaticInvokeChannelsState.Parked -> "parked"
        is StaticInvokeChannelsState.Repairing -> "repairing"
        is StaticInvokeChannelsState.Steady -> "steady"
        is StaticInvokeChannelsState.Watching -> "watching"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticInvokeChannelsState): Int = when (state) {
        is StaticInvokeChannelsState.Parked -> 3
        is StaticInvokeChannelsState.Repairing -> 2
        is StaticInvokeChannelsState.Steady -> 1
        is StaticInvokeChannelsState.Watching -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticInvokeChannelsEvent? = when (name) {
        "camera.link" -> StaticInvokeChannelsEvent.Camera.Link
        "channel.lost" -> StaticInvokeChannelsEvent.Channel.Lost
        "channel.restored" -> StaticInvokeChannelsEvent.Channel.Restored
        "done.invoke" -> StaticInvokeChannelsEvent.Done.Invoke.Self
        "done.invoke.cam0" -> StaticInvokeChannelsEvent.Done.Invoke.Cam0
        "done.invoke.cam1" -> StaticInvokeChannelsEvent.Done.Invoke.Cam1
        "done.invoke.cam2" -> StaticInvokeChannelsEvent.Done.Invoke.Cam2
        "done.invoke.cam3" -> StaticInvokeChannelsEvent.Done.Invoke.Cam3
        "error.communication" -> StaticInvokeChannelsEvent.Error.Communication
        "error.execution" -> StaticInvokeChannelsEvent.Error.Execution
        "fault" -> StaticInvokeChannelsEvent.Fault
        "park" -> StaticInvokeChannelsEvent.Park
        "ready" -> StaticInvokeChannelsEvent.Ready
        "recover" -> StaticInvokeChannelsEvent.Recover
        "unpark" -> StaticInvokeChannelsEvent.Unpark
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticInvokeChannelsEvent): String? = when (event) {
        is StaticInvokeChannelsEvent.Camera.Link -> "camera.link"
        is StaticInvokeChannelsEvent.Channel.Lost -> "channel.lost"
        is StaticInvokeChannelsEvent.Channel.Restored -> "channel.restored"
        is StaticInvokeChannelsEvent.Done.Invoke.Self -> "done.invoke"
        is StaticInvokeChannelsEvent.Done.Invoke.Cam0 -> "done.invoke.cam0"
        is StaticInvokeChannelsEvent.Done.Invoke.Cam1 -> "done.invoke.cam1"
        is StaticInvokeChannelsEvent.Done.Invoke.Cam2 -> "done.invoke.cam2"
        is StaticInvokeChannelsEvent.Done.Invoke.Cam3 -> "done.invoke.cam3"
        is StaticInvokeChannelsEvent.Error.Communication -> "error.communication"
        is StaticInvokeChannelsEvent.Error.Execution -> "error.execution"
        is StaticInvokeChannelsEvent.Fault -> "fault"
        is StaticInvokeChannelsEvent.Park -> "park"
        is StaticInvokeChannelsEvent.Ready -> "ready"
        is StaticInvokeChannelsEvent.Recover -> "recover"
        is StaticInvokeChannelsEvent.Unpark -> "unpark"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticInvokeChannelsState, event: StaticInvokeChannelsEvent?): EnabledTransition<StaticInvokeChannelsState, HistoryId>? = when (state) {
        is StaticInvokeChannelsState.Parked -> firstEnabledTransitionOfParked(state, event)
        is StaticInvokeChannelsState.Repairing -> firstEnabledTransitionOfRepairing(state, event)
        is StaticInvokeChannelsState.Steady -> firstEnabledTransitionOfSteady(state, event)
        is StaticInvokeChannelsState.Watching -> firstEnabledTransitionOfWatching(state, event)
    }


    // parked's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfParked(state: StaticInvokeChannelsState, event: StaticInvokeChannelsEvent?): EnabledTransition<StaticInvokeChannelsState, HistoryId>? = when {
        event is StaticInvokeChannelsEvent.Unpark -> TransitionsPart0.transitionParkedAt0
        else -> null
    }


    // repairing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRepairing(state: StaticInvokeChannelsState, event: StaticInvokeChannelsEvent?): EnabledTransition<StaticInvokeChannelsState, HistoryId>? = when {
        event is StaticInvokeChannelsEvent.Channel.Lost -> TransitionsPart0.transitionRepairingAt0
        event is StaticInvokeChannelsEvent.Channel.Restored && vAsked0 -> TransitionsPart0.transitionRepairingAt1
        event is StaticInvokeChannelsEvent.Channel.Restored && vAsked1 -> TransitionsPart0.transitionRepairingAt2
        event is StaticInvokeChannelsEvent.Channel.Restored && vAsked2 -> TransitionsPart0.transitionRepairingAt3
        event is StaticInvokeChannelsEvent.Channel.Restored && vAsked3 -> TransitionsPart0.transitionRepairingAt4
        event is StaticInvokeChannelsEvent.Channel.Restored -> TransitionsPart0.transitionRepairingAt5
        else -> null
    }


    // steady's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfSteady(state: StaticInvokeChannelsState, event: StaticInvokeChannelsEvent?): EnabledTransition<StaticInvokeChannelsState, HistoryId>? = when {
        event is StaticInvokeChannelsEvent.Channel.Lost -> TransitionsPart0.transitionSteadyAt0
        else -> null
    }


    // watching's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWatching(state: StaticInvokeChannelsState, event: StaticInvokeChannelsEvent?): EnabledTransition<StaticInvokeChannelsState, HistoryId>? = when {
        event is StaticInvokeChannelsEvent.Camera.Link -> TransitionsPart0.transitionWatchingAt0
        event is StaticInvokeChannelsEvent.Done.Invoke.Cam0 -> TransitionsPart0.transitionWatchingAt1
        event is StaticInvokeChannelsEvent.Done.Invoke.Cam1 -> TransitionsPart0.transitionWatchingAt2
        event is StaticInvokeChannelsEvent.Done.Invoke.Cam2 -> TransitionsPart0.transitionWatchingAt3
        event is StaticInvokeChannelsEvent.Done.Invoke.Cam3 -> TransitionsPart0.transitionWatchingAt4
        event is StaticInvokeChannelsEvent.Park -> TransitionsPart0.transitionWatchingAt5
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_invoke_channels.scxml:42 :: _machine
    override fun onEntry(state: StaticInvokeChannelsState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticInvokeChannelsState.Parked -> onEntryOfParked()
            is StaticInvokeChannelsState.Repairing -> onEntryOfRepairing()
            is StaticInvokeChannelsState.Steady -> onEntryOfSteady()
            is StaticInvokeChannelsState.Watching -> onEntryOfWatching()
        }
    }


    private fun onEntryOfParked() {
                // SCE-MAP: static_invoke_channels.scxml:160 :: parked :: _state_body
    }

    private fun onEntryOfRepairing() {
                // SCE-MAP: static_invoke_channels.scxml:111 :: repairing :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            if (try { vGrants = com.sce.forge.runtime.SceChecked.add(vGrants, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='grants'>: an integer operation overflowed or failed"); true }) {
                return@run
            }


            if (vMending == 0.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam0", "recover", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam0'> names an invocation that is not running", "__send_8")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }


            if (vMending == 1.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam1", "recover", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam1'> names an invocation that is not running", "__send_9")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }


            if (vMending == 2.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam2", "recover", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam2'> names an invocation that is not running", "__send_10")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }


            if (vMending == 3.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam3", "recover", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam3'> names an invocation that is not running", "__send_11")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }
                }
    }

    private fun onEntryOfSteady() {
                // SCE-MAP: static_invoke_channels.scxml:106 :: steady :: _state_body
    }

    private fun onEntryOfWatching() {
                // SCE-MAP: static_invoke_channels.scxml:59 :: watching :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            vQueued = 0.toUByte()

            vRetired = 0.toUByte()

            vAsked0 = false

            vAsked1 = false

            vAsked2 = false

            vAsked3 = false
                }
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("cam0", StaticInvokeChannelsState.Watching)
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("cam1", StaticInvokeChannelsState.Watching)
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("cam2", StaticInvokeChannelsState.Watching)
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("cam3", StaticInvokeChannelsState.Watching)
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
    private fun deferStaticInvoke(invokeId: String, state: StaticInvokeChannelsState) {
        when (invokeId) {
            "cam0" -> startInvokeOfWatchingAt0(state)
            "cam1" -> startInvokeOfWatchingAt1(state)
            "cam2" -> startInvokeOfWatchingAt2(state)
            "cam3" -> startInvokeOfWatchingAt3(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfWatchingAt0(state: StaticInvokeChannelsState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "watching.${nextInvokeStart("cam0")}.cam0"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticChannelStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = StaticChannelStateMachine.InvokeParams()
                    childSeed.camera = 0.toUByte()
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("cam0", childSM, false, StaticInvokeChannelsEvent.Done.Invoke.Cam0, "", generatedInvokeId, "static_channel", "static_channel", "cam0")
                }
            }
    }

    private fun startInvokeOfWatchingAt1(state: StaticInvokeChannelsState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "watching.${nextInvokeStart("cam1")}.cam1"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticChannelStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = StaticChannelStateMachine.InvokeParams()
                    childSeed.camera = 1.toUByte()
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("cam1", childSM, false, StaticInvokeChannelsEvent.Done.Invoke.Cam1, "", generatedInvokeId, "static_channel", "static_channel", "cam1")
                }
            }
    }

    private fun startInvokeOfWatchingAt2(state: StaticInvokeChannelsState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "watching.${nextInvokeStart("cam2")}.cam2"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticChannelStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = StaticChannelStateMachine.InvokeParams()
                    childSeed.camera = 2.toUByte()
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("cam2", childSM, false, StaticInvokeChannelsEvent.Done.Invoke.Cam2, "", generatedInvokeId, "static_channel", "static_channel", "cam2")
                }
            }
    }

    private fun startInvokeOfWatchingAt3(state: StaticInvokeChannelsState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "watching.${nextInvokeStart("cam3")}.cam3"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticChannelStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = StaticChannelStateMachine.InvokeParams()
                    childSeed.camera = 3.toUByte()
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("cam3", childSM, false, StaticInvokeChannelsEvent.Done.Invoke.Cam3, "", generatedInvokeId, "static_channel", "static_channel", "cam3")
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
    override fun buildSavedChild(child: SavedChild): ResumedChild<StaticInvokeChannelsEvent> = when (child.id) {
        "cam0" -> savedChildOfWatchingAt0(child)
        "cam1" -> savedChildOfWatchingAt1(child)
        "cam2" -> savedChildOfWatchingAt2(child)
        "cam3" -> savedChildOfWatchingAt3(child)
        else -> throw StateRefusal("the document has no child session '${child.id}'")
    }


    private fun savedChildOfWatchingAt0(child: SavedChild): ResumedChild<StaticInvokeChannelsEvent> =
        if (child.document == "static_channel") {
            ResumedChild(
                StaticChannelStateMachine(),
                false, StaticInvokeChannelsEvent.Done.Invoke.Cam0, "", "static_channel", "cam0",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    private fun savedChildOfWatchingAt1(child: SavedChild): ResumedChild<StaticInvokeChannelsEvent> =
        if (child.document == "static_channel") {
            ResumedChild(
                StaticChannelStateMachine(),
                false, StaticInvokeChannelsEvent.Done.Invoke.Cam1, "", "static_channel", "cam1",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    private fun savedChildOfWatchingAt2(child: SavedChild): ResumedChild<StaticInvokeChannelsEvent> =
        if (child.document == "static_channel") {
            ResumedChild(
                StaticChannelStateMachine(),
                false, StaticInvokeChannelsEvent.Done.Invoke.Cam2, "", "static_channel", "cam2",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    private fun savedChildOfWatchingAt3(child: SavedChild): ResumedChild<StaticInvokeChannelsEvent> =
        if (child.document == "static_channel") {
            ResumedChild(
                StaticChannelStateMachine(),
                false, StaticInvokeChannelsEvent.Done.Invoke.Cam3, "", "static_channel", "cam3",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_invoke_channels.scxml:42 :: _machine
    override fun onExit(state: StaticInvokeChannelsState) {
        when (state) {
            is StaticInvokeChannelsState.Parked -> onExitOfParked()
            is StaticInvokeChannelsState.Repairing -> onExitOfRepairing()
            is StaticInvokeChannelsState.Steady -> onExitOfSteady()
            is StaticInvokeChannelsState.Watching -> onExitOfWatching()
        }
    }


    private fun onExitOfParked() {
                // SCE-MAP: static_invoke_channels.scxml:160 :: parked :: _state_body
    }

    private fun onExitOfRepairing() {
                // SCE-MAP: static_invoke_channels.scxml:111 :: repairing :: _state_body
    }

    private fun onExitOfSteady() {
                // SCE-MAP: static_invoke_channels.scxml:106 :: steady :: _state_body
    }

    private fun onExitOfWatching() {
                // SCE-MAP: static_invoke_channels.scxml:59 :: watching :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StaticInvokeChannelsState.Watching)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("cam0")
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("cam1")
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("cam2")
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("cam3")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_invoke_channels.scxml:42 :: _machine
    override fun executeTransitionContent(source: StaticInvokeChannelsState, transitionIndex: Int) {
        when (source) {
            is StaticInvokeChannelsState.Repairing -> transitionContentOfRepairing(transitionIndex)
            is StaticInvokeChannelsState.Steady -> transitionContentOfSteady(transitionIndex)
            is StaticInvokeChannelsState.Watching -> transitionContentOfWatching(transitionIndex)
            else -> {}
        }
    }


    // The content of `repairing`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfRepairing(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfRepairingAt0()
            1 -> transitionContentOfRepairingAt1()
            2 -> transitionContentOfRepairingAt2()
            3 -> transitionContentOfRepairingAt3()
            4 -> transitionContentOfRepairingAt4()
            5 -> transitionContentOfRepairingAt5()
            else -> {}
        }
    }


    private fun transitionContentOfRepairingAt0() {
                // SCE-MAP: static_invoke_channels.scxml:119 :: repairing :: _transition_0
                if (pendingChannelLostPayload == null) {
                    return
                }


            if (pendingChannelLostPayload!!.camera == 0.toUByte()) {

            vAsked0 = true
            }


            if (pendingChannelLostPayload!!.camera == 1.toUByte()) {

            vAsked1 = true
            }


            if (pendingChannelLostPayload!!.camera == 2.toUByte()) {

            vAsked2 = true
            }


            if (pendingChannelLostPayload!!.camera == 3.toUByte()) {

            vAsked3 = true
            }

            if (try { vQueued = com.sce.forge.runtime.SceChecked.add(vQueued, 1.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='queued'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfRepairingAt1() {
                // SCE-MAP: static_invoke_channels.scxml:126 :: repairing :: _transition_1
                if (pendingChannelRestoredPayload == null) {
                    return
                }

            if (try { vMends = com.sce.forge.runtime.SceChecked.add(vMends, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='mends'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vMended = pendingChannelRestoredPayload!!.camera

            vAsked0 = false

            if (try { vQueued = com.sce.forge.runtime.SceChecked.sub(vQueued, 1.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='queued'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vMending = 0.toUByte()
    }

    private fun transitionContentOfRepairingAt2() {
                // SCE-MAP: static_invoke_channels.scxml:133 :: repairing :: _transition_2
                if (pendingChannelRestoredPayload == null) {
                    return
                }

            if (try { vMends = com.sce.forge.runtime.SceChecked.add(vMends, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='mends'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vMended = pendingChannelRestoredPayload!!.camera

            vAsked1 = false

            if (try { vQueued = com.sce.forge.runtime.SceChecked.sub(vQueued, 1.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='queued'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vMending = 1.toUByte()
    }

    private fun transitionContentOfRepairingAt3() {
                // SCE-MAP: static_invoke_channels.scxml:140 :: repairing :: _transition_3
                if (pendingChannelRestoredPayload == null) {
                    return
                }

            if (try { vMends = com.sce.forge.runtime.SceChecked.add(vMends, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='mends'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vMended = pendingChannelRestoredPayload!!.camera

            vAsked2 = false

            if (try { vQueued = com.sce.forge.runtime.SceChecked.sub(vQueued, 1.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='queued'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vMending = 2.toUByte()
    }

    private fun transitionContentOfRepairingAt4() {
                // SCE-MAP: static_invoke_channels.scxml:147 :: repairing :: _transition_4
                if (pendingChannelRestoredPayload == null) {
                    return
                }

            if (try { vMends = com.sce.forge.runtime.SceChecked.add(vMends, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='mends'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vMended = pendingChannelRestoredPayload!!.camera

            vAsked3 = false

            if (try { vQueued = com.sce.forge.runtime.SceChecked.sub(vQueued, 1.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='queued'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vMending = 3.toUByte()
    }

    private fun transitionContentOfRepairingAt5() {
                // SCE-MAP: static_invoke_channels.scxml:154 :: repairing :: _transition_5
                if (pendingChannelRestoredPayload == null) {
                    return
                }

            if (try { vMends = com.sce.forge.runtime.SceChecked.add(vMends, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='mends'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vMended = pendingChannelRestoredPayload!!.camera
    }

    // The content of `steady`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfSteady(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfSteadyAt0()
            else -> {}
        }
    }


    private fun transitionContentOfSteadyAt0() {
                // SCE-MAP: static_invoke_channels.scxml:107 :: steady :: _transition_0
                if (pendingChannelLostPayload == null) {
                    return
                }

            vMending = pendingChannelLostPayload!!.camera
    }

    // The content of `watching`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfWatching(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfWatchingAt0()
            1 -> transitionContentOfWatchingAt1()
            2 -> transitionContentOfWatchingAt2()
            3 -> transitionContentOfWatchingAt3()
            4 -> transitionContentOfWatchingAt4()
            else -> {}
        }
    }


    private fun transitionContentOfWatchingAt0() {
                // SCE-MAP: static_invoke_channels.scxml:80 :: watching :: _transition_0
                if (pendingCameraLinkPayload == null) {
                    return
                }


            if (pendingCameraLinkPayload!!.up) {


            if (pendingCameraLinkPayload!!.camera == 0.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam0", "ready", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam0'> names an invocation that is not running", "__send_0")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }


            if (pendingCameraLinkPayload!!.camera == 1.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam1", "ready", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam1'> names an invocation that is not running", "__send_1")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }


            if (pendingCameraLinkPayload!!.camera == 2.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam2", "ready", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam2'> names an invocation that is not running", "__send_2")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }


            if (pendingCameraLinkPayload!!.camera == 3.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam3", "ready", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam3'> names an invocation that is not running", "__send_3")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }
            } else {


            if (pendingCameraLinkPayload!!.camera == 0.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam0", "fault", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam0'> names an invocation that is not running", "__send_4")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }


            if (pendingCameraLinkPayload!!.camera == 1.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam1", "fault", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam1'> names an invocation that is not running", "__send_5")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }


            if (pendingCameraLinkPayload!!.camera == 2.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam2", "fault", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam2'> names an invocation that is not running", "__send_6")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }


            if (pendingCameraLinkPayload!!.camera == 3.toUByte()) {


            if (run send@{
            val sendData = ""
            // W3C SCXML 6.4 (test192): Send event to invoked child. The build
            // refused a target naming no invocation above; one that is not
            // running is not there to reach (W3C SCXML C.1).
            if (!sendToChild("cam3", "fault", sendData)) {
                raisePlatformError(StaticInvokeChannelsEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_cam3'> names an invocation that is not running", "__send_7")
                return@send true
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
            }
            }
    }

    private fun transitionContentOfWatchingAt1() {
                // SCE-MAP: static_invoke_channels.scxml:93 :: watching :: _transition_1

            if (try { vRetired = com.sce.forge.runtime.SceChecked.add(vRetired, 1.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='retired'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWatchingAt2() {
                // SCE-MAP: static_invoke_channels.scxml:96 :: watching :: _transition_2

            if (try { vRetired = com.sce.forge.runtime.SceChecked.add(vRetired, 2.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='retired'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWatchingAt3() {
                // SCE-MAP: static_invoke_channels.scxml:99 :: watching :: _transition_3

            if (try { vRetired = com.sce.forge.runtime.SceChecked.add(vRetired, 4.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='retired'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfWatchingAt4() {
                // SCE-MAP: static_invoke_channels.scxml:102 :: watching :: _transition_4

            if (try { vRetired = com.sce.forge.runtime.SceChecked.add(vRetired, 8.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeChannelsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='retired'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
