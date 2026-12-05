// SCE-GENERATED — DO NOT EDIT
// source-hash: 0f2f61186dadf65e4e83f0cb20a4e7c1c4c870a2ca04aa7560ed73cd75683622
// source: static_send_namelist.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_send_namelist.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_send_namelist.scxml:13 :: _machine

package com.sce.integration.static_datamodel.static_send_namelist

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticSendNamelistState : State {
    data object Viewing : StaticSendNamelistState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticSendNamelistEvent : Event {
    sealed interface Error : StaticSendNamelistEvent {
        data object Execution : Error
    }
    data object Pick : StaticSendNamelistEvent
    sealed interface Send : StaticSendNamelistEvent {
        data object Mixed : Send
        data object Names : Send
    }
    sealed interface View : StaticSendNamelistEvent {
        data object Shown : View
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticSendNamelistPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticSendNamelistViewShownPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `view.shown`. Consumers inject it via the `raiseViewShown` seam
// on the machine — they never name this class directly.
data class StaticSendNamelistViewShownPayload(val layout: StaticSendNamelistViewModeEnum, val zoom: UByte)


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: an `enum:ViewMode` datamodel value. */
enum class StaticSendNamelistViewModeEnum(val declaredName: String) {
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
        fun fromSaved(value: Any?, what: String): StaticSendNamelistViewModeEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of ViewMode")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): StaticSendNamelistViewModeEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
// --- State Machine (W3C SCXML) ---

class StaticSendNamelistStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticSendNamelistState, StaticSendNamelistEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticSendNamelistEvent> = setOf(
        StaticSendNamelistEvent.View.Shown,
    )

    override fun tracesEventData(event: StaticSendNamelistEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `layout` datamodel variable, published (`sce:direction="out"`). */
    private var vLayout: StaticSendNamelistViewModeEnum = StaticSendNamelistViewModeEnum.WEEK

    /** What the published `layout` holds. */
    val layout: StaticSendNamelistViewModeEnum get() = vLayout
    /** W3C SCXML 5.2: the `zoom` datamodel variable, published (`sce:direction="out"`). */
    private var vZoom: UByte = 3.toUByte()

    /** What the published `zoom` holds. */
    val zoom: UByte get() = vZoom
    /** W3C SCXML 5.2: the `received` datamodel variable, published (`sce:direction="out"`). */
    private var vReceived: StaticSendNamelistViewModeEnum = StaticSendNamelistViewModeEnum.MONTH

    /** What the published `received` holds. */
    val received: StaticSendNamelistViewModeEnum get() = vReceived
    /** W3C SCXML 5.2: the `level` datamodel variable, published (`sce:direction="out"`). */
    private var vLevel: UByte = 0.toUByte()

    /** What the published `level` holds. */
    val level: UByte get() = vLevel
    /** W3C SCXML 5.2: the `deliveries` datamodel variable, published (`sce:direction="out"`). */
    private var vDeliveries: UInt = 0.toUInt()

    /** What the published `deliveries` holds. */
    val deliveries: UInt get() = vDeliveries

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var zoom: UByte? = null
        var level: UByte? = null
        var deliveries: UInt? = null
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
        vLayout = StaticSendNamelistViewModeEnum.WEEK
        vZoom = params.zoom ?: (3.toUByte())
        vReceived = StaticSendNamelistViewModeEnum.MONTH
        vLevel = params.level ?: (0.toUByte())
        vDeliveries = params.deliveries ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val layout: StaticSendNamelistViewModeEnum,
        val zoom: UByte,
        val received: StaticSendNamelistViewModeEnum,
        val level: UByte,
        val deliveries: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticSendNamelistState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        layout = vLayout,
        zoom = vZoom,
        received = vReceived,
        level = vLevel,
        deliveries = vDeliveries,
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
        first = "4c5fcd09ccb548a79be78a0a5ea36c3c9f17a5dfb4706bc3b43fd85462ba40d9",
        revised = "87f4f5810c33f9a12f673899e60ceb33c0f6a149ce6aa220e3ab32c3a77c8f23",
        format2First = "16febb7498164599d53f3e3d58a01519e95524ba7cefbf3bad4f9cc092be55be",
        format2Revised = "269f7e6c12c145c071ff88e74b99934e502cee8877afee65ddedea936e511571",
        records = listOf(
        ),
        enums = listOf(
            EnumLineage(
                key = "enum:enum_view_mode.scxml",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                holders = listOf(
                    EnumHolder("layout", null, false),
                    EnumHolder("received", null, false),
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
        variables += "layout" to vLayout.toSaved()
        variables += "zoom" to SavedValues.of(vZoom)
        variables += "received" to vReceived.toSaved()
        variables += "level" to SavedValues.of(vLevel)
        variables += "deliveries" to SavedValues.of(vDeliveries)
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
        vLayout = StaticSendNamelistViewModeEnum.fromSaved(savedGrown.variable("layout"), "layout")
        vZoom = SavedValues.uint8(savedGrown.variable("zoom"), "zoom")
        vReceived = StaticSendNamelistViewModeEnum.fromSaved(savedGrown.variable("received"), "received")
        vLevel = SavedValues.uint8(savedGrown.variable("level"), "level")
        vDeliveries = SavedValues.uint32(savedGrown.variable("deliveries"), "deliveries")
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
        StaticSendNamelistViewModeEnum.fromSaved(savedGrown.variable("layout"), "layout")
        SavedValues.uint8(savedGrown.variable("zoom"), "zoom")
        StaticSendNamelistViewModeEnum.fromSaved(savedGrown.variable("received"), "received")
        SavedValues.uint8(savedGrown.variable("level"), "level")
        SavedValues.uint32(savedGrown.variable("deliveries"), "deliveries")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingViewShownPayload: StaticSendNamelistViewShownPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticSendNamelistEvent, metadata: EventMetadata) {
        pendingViewShownPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticSendNamelistViewShownPayload -> pendingViewShownPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticSendNamelistEvent.View.Shown) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingViewShownPayload = StaticSendNamelistViewShownPayload(fields.string("layout").let { name -> StaticSendNamelistViewModeEnum.entries.firstOrNull { it.declaredName == name } ?: throw fields.field("layout").unknownVariant(name, "ViewMode") }, fields.uint8("zoom"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `view.shown` — binds the event name and the payload field values in one call.
    fun raiseViewShown(layout: StaticSendNamelistViewModeEnum, zoom: UByte) {
        send(
            StaticSendNamelistEvent.View.Shown,
            EventMetadata(
                type = "external",
                typedPayload = StaticSendNamelistViewShownPayload(layout, zoom),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("layout" to layout.declaredName, "zoom" to zoom))
            )
        )
    }


    override val initialState: StaticSendNamelistState = StaticSendNamelistState.Viewing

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
    override val documentInitialTargets: List<EntryTarget<StaticSendNamelistState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticSendNamelistState, HistoryId>> =
            listOf(StateTarget(StaticSendNamelistState.Viewing))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: viewing's transition 0, as the microstep reads it.
        val transitionViewingAt0 = EnabledTransition<StaticSendNamelistState, HistoryId>(
            StaticSendNamelistState.Viewing,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 1, as the microstep reads it.
        val transitionViewingAt1 = EnabledTransition<StaticSendNamelistState, HistoryId>(
            StaticSendNamelistState.Viewing,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 2, as the microstep reads it.
        val transitionViewingAt2 = EnabledTransition<StaticSendNamelistState, HistoryId>(
            StaticSendNamelistState.Viewing,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 3, as the microstep reads it.
        val transitionViewingAt3 = EnabledTransition<StaticSendNamelistState, HistoryId>(
            StaticSendNamelistState.Viewing,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticSendNamelistState? = when (stateId) {
        "viewing" -> StaticSendNamelistState.Viewing
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticSendNamelistState): String = when (state) {
        is StaticSendNamelistState.Viewing -> "viewing"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticSendNamelistState): Int = when (state) {
        is StaticSendNamelistState.Viewing -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticSendNamelistEvent? = when (name) {
        "error.execution" -> StaticSendNamelistEvent.Error.Execution
        "pick" -> StaticSendNamelistEvent.Pick
        "send.mixed" -> StaticSendNamelistEvent.Send.Mixed
        "send.names" -> StaticSendNamelistEvent.Send.Names
        "view.shown" -> StaticSendNamelistEvent.View.Shown
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticSendNamelistEvent): String? = when (event) {
        is StaticSendNamelistEvent.Error.Execution -> "error.execution"
        is StaticSendNamelistEvent.Pick -> "pick"
        is StaticSendNamelistEvent.Send.Mixed -> "send.mixed"
        is StaticSendNamelistEvent.Send.Names -> "send.names"
        is StaticSendNamelistEvent.View.Shown -> "view.shown"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticSendNamelistState, event: StaticSendNamelistEvent?): EnabledTransition<StaticSendNamelistState, HistoryId>? = when (state) {
        is StaticSendNamelistState.Viewing -> firstEnabledTransitionOfViewing(state, event)
    }


    // viewing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfViewing(state: StaticSendNamelistState, event: StaticSendNamelistEvent?): EnabledTransition<StaticSendNamelistState, HistoryId>? = when {
        event is StaticSendNamelistEvent.Pick -> TransitionsPart0.transitionViewingAt0
        event is StaticSendNamelistEvent.Send.Names -> TransitionsPart0.transitionViewingAt1
        event is StaticSendNamelistEvent.Send.Mixed -> TransitionsPart0.transitionViewingAt2
        event is StaticSendNamelistEvent.View.Shown -> TransitionsPart0.transitionViewingAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_send_namelist.scxml:13 :: _machine
    override fun onEntry(state: StaticSendNamelistState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticSendNamelistState.Viewing -> onEntryOfViewing()
        }
    }


    private fun onEntryOfViewing() {
                // SCE-MAP: static_send_namelist.scxml:24 :: viewing :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_send_namelist.scxml:13 :: _machine
    override fun onExit(state: StaticSendNamelistState) {
        when (state) {
            is StaticSendNamelistState.Viewing -> onExitOfViewing()
        }
    }


    private fun onExitOfViewing() {
                // SCE-MAP: static_send_namelist.scxml:24 :: viewing :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_send_namelist.scxml:13 :: _machine
    override fun executeTransitionContent(source: StaticSendNamelistState, transitionIndex: Int) {
        when (source) {
            is StaticSendNamelistState.Viewing -> transitionContentOfViewing(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfViewingAt0() {
                // SCE-MAP: static_send_namelist.scxml:25 :: viewing :: _transition_0

            vLayout = StaticSendNamelistViewModeEnum.AGENDA_LIST

            vZoom = 9.toUByte()
    }

    private fun transitionContentOfViewingAt1() {
                // SCE-MAP: static_send_namelist.scxml:29 :: viewing :: _transition_1


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "layout", (vLayout).declaredName)

            putParam(sendPayload, "zoom", (vZoom).toLong())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.2: send to this session's external queue
            send(StaticSendNamelistEvent.View.Shown, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfViewingAt2() {
                // SCE-MAP: static_send_namelist.scxml:32 :: viewing :: _transition_2


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            try {
                putParam(sendPayload, "zoom", (com.sce.forge.runtime.SceChecked.add(vZoom, 1.toUByte())).toLong())
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                // docs/adr/0167, D1: a value that cannot be computed refuses the event
                // whole: one error, nothing delivered, and the error ends the block
                // (W3C SCXML 6.2, 4.9).
                raisePlatformError(StaticSendNamelistEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> <param name='zoom'> could not be computed, so the event is not sent", "__send_1")
                return@send true
            }

            putParam(sendPayload, "layout", (vLayout).declaredName)

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.2: send to this session's external queue
            send(StaticSendNamelistEvent.View.Shown, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfViewingAt3() {
                // SCE-MAP: static_send_namelist.scxml:37 :: viewing :: _transition_3
                if (pendingViewShownPayload == null) {
                    return
                }

            vReceived = pendingViewShownPayload!!.layout

            vLevel = pendingViewShownPayload!!.zoom

            if (try { vDeliveries = com.sce.forge.runtime.SceChecked.add(vDeliveries, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendNamelistEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='deliveries'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
