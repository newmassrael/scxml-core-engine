// SCE-GENERATED — DO NOT EDIT
// source-hash: b657a6301943241af3ea8122386eb38276efd7389c3137c6cc8f99edfa824f1e
// source: static_send_content.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_send_content.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_send_content.scxml:14 :: _machine

package com.sce.integration.static_datamodel.static_send_content

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticSendContentState : State {
    data object Viewing : StaticSendContentState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticSendContentEvent : Event {
    data object Bump : StaticSendContentEvent
    sealed interface Error : StaticSendContentEvent {
        data object Execution : Error
    }
    sealed interface Send : StaticSendContentEvent {
        data object Record : Send
    }
    sealed interface View : StaticSendContentEvent {
        data object Relayed : View
        data object Shown : View
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticSendContentPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticSendContentViewRelayedPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `view.relayed`. Consumers inject it via the `raiseViewRelayed` seam
// on the machine — they never name this class directly.
data class StaticSendContentViewRelayedPayload(val layout: StaticSendContentViewModeEnum, val zoom: UByte)

// StaticSendContentViewShownPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `view.shown`. Consumers inject it via the `raiseViewShown` seam
// on the machine — they never name this class directly.
data class StaticSendContentViewShownPayload(val layout: StaticSendContentViewModeEnum, val zoom: UByte)


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: an `enum:ViewMode` datamodel value. */
enum class StaticSendContentViewModeEnum(val declaredName: String) {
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
        fun fromSaved(value: Any?, what: String): StaticSendContentViewModeEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of ViewMode")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): StaticSendContentViewModeEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
/** SCE Accepted Subset §2.15: a `record:View` datamodel value. */
data class StaticSendContentViewRecord(val layout: StaticSendContentViewModeEnum, val zoom: UByte) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("layout" to layout.toSaved(), "zoom" to SavedValues.of(zoom))

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticSendContentViewRecord = StaticSendContentViewRecord(layout = StaticSendContentViewModeEnum.fromSaved(SavedValues.field(value, what, "layout"), "$what.layout"), zoom = SavedValues.uint8(SavedValues.field(value, what, "zoom"), "$what.zoom"))
    }
}
// --- State Machine (W3C SCXML) ---

class StaticSendContentStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticSendContentState, StaticSendContentEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticSendContentEvent> = setOf(
        StaticSendContentEvent.View.Relayed,
        StaticSendContentEvent.View.Shown,
    )

    override fun tracesEventData(event: StaticSendContentEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `shown` datamodel variable, published (`sce:direction="out"`). */
    private var vShown: StaticSendContentViewRecord = StaticSendContentViewRecord(layout = StaticSendContentViewModeEnum.DAY, zoom = 2.toUByte())

    /** What the published `shown` holds. */
    val shown: StaticSendContentViewRecord get() = vShown
    /** W3C SCXML 5.2: the `received` datamodel variable, published (`sce:direction="out"`). */
    private var vReceived: StaticSendContentViewModeEnum = StaticSendContentViewModeEnum.MONTH

    /** What the published `received` holds. */
    val received: StaticSendContentViewModeEnum get() = vReceived
    /** W3C SCXML 5.2: the `level` datamodel variable, published (`sce:direction="out"`). */
    private var vLevel: UByte = 0.toUByte()

    /** What the published `level` holds. */
    val level: UByte get() = vLevel
    /** W3C SCXML 5.2: the `relays` datamodel variable, published (`sce:direction="out"`). */
    private var vRelays: UInt = 0.toUInt()

    /** What the published `relays` holds. */
    val relays: UInt get() = vRelays

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var level: UByte? = null
        var relays: UInt? = null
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
        vShown = StaticSendContentViewRecord(layout = StaticSendContentViewModeEnum.DAY, zoom = 2.toUByte())
        vReceived = StaticSendContentViewModeEnum.MONTH
        vLevel = params.level ?: (0.toUByte())
        vRelays = params.relays ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val shown: StaticSendContentViewRecord,
        val received: StaticSendContentViewModeEnum,
        val level: UByte,
        val relays: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticSendContentState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        shown = vShown,
        received = vReceived,
        level = vLevel,
        relays = vRelays,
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
        first = "6f33e5b00a3a440af82bab37051ecfb5a5a93fab315376e997123933d7aa034e",
        revised = "cde129524ee5f351001fc3bfe85e45638f9602adfb1eafc0335c4aeb2f6ec51b",
        format2First = "4bf189c4ee8d5e8b3e8fedae3e4a2c1e29e96ae199286f52d04877741cd5c027",
        format2Revised = "fa1c69819a3e2f8e92cb2938fa14c111813365c6eea453a634f658cdb689cc01",
        records = listOf(
            RecordLineage(
                event = "view.shown",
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
        ),
        enums = listOf(
            EnumLineage(
                key = "enum:enum_view_mode.scxml",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                holders = listOf(
                    EnumHolder("shown", "layout", false),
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
        variables += "shown" to vShown.toSaved()
        variables += "received" to vReceived.toSaved()
        variables += "level" to SavedValues.of(vLevel)
        variables += "relays" to SavedValues.of(vRelays)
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
        vShown = StaticSendContentViewRecord.fromSaved(savedGrown.variable("shown"), "shown")
        vReceived = StaticSendContentViewModeEnum.fromSaved(savedGrown.variable("received"), "received")
        vLevel = SavedValues.uint8(savedGrown.variable("level"), "level")
        vRelays = SavedValues.uint32(savedGrown.variable("relays"), "relays")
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
        StaticSendContentViewRecord.fromSaved(savedGrown.variable("shown"), "shown")
        StaticSendContentViewModeEnum.fromSaved(savedGrown.variable("received"), "received")
        SavedValues.uint8(savedGrown.variable("level"), "level")
        SavedValues.uint32(savedGrown.variable("relays"), "relays")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingViewRelayedPayload: StaticSendContentViewRelayedPayload? = null
    private var pendingViewShownPayload: StaticSendContentViewShownPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticSendContentEvent, metadata: EventMetadata) {
        pendingViewRelayedPayload = null
        pendingViewShownPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticSendContentViewRelayedPayload -> pendingViewRelayedPayload = tp
            is StaticSendContentViewShownPayload -> pendingViewShownPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticSendContentEvent.View.Relayed) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingViewRelayedPayload = StaticSendContentViewRelayedPayload(fields.string("layout").let { name -> StaticSendContentViewModeEnum.entries.firstOrNull { it.declaredName == name } ?: throw fields.field("layout").unknownVariant(name, "ViewMode") }, fields.uint8("zoom"))
                } else if (event == StaticSendContentEvent.View.Shown) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingViewShownPayload = StaticSendContentViewShownPayload(fields.string("layout").let { name -> StaticSendContentViewModeEnum.entries.firstOrNull { it.declaredName == name } ?: throw fields.field("layout").unknownVariant(name, "ViewMode") }, fields.uint8("zoom"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `view.relayed` — binds the event name and the payload field values in one call.
    fun raiseViewRelayed(layout: StaticSendContentViewModeEnum, zoom: UByte) {
        send(
            StaticSendContentEvent.View.Relayed,
            EventMetadata(
                type = "external",
                typedPayload = StaticSendContentViewRelayedPayload(layout, zoom),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("layout" to layout.declaredName, "zoom" to zoom))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `view.shown` — binds the event name and the payload field values in one call.
    fun raiseViewShown(layout: StaticSendContentViewModeEnum, zoom: UByte) {
        send(
            StaticSendContentEvent.View.Shown,
            EventMetadata(
                type = "external",
                typedPayload = StaticSendContentViewShownPayload(layout, zoom),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("layout" to layout.declaredName, "zoom" to zoom))
            )
        )
    }


    override val initialState: StaticSendContentState = StaticSendContentState.Viewing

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
    override val documentInitialTargets: List<EntryTarget<StaticSendContentState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticSendContentState, HistoryId>> =
            listOf(StateTarget(StaticSendContentState.Viewing))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: viewing's transition 0, as the microstep reads it.
        val transitionViewingAt0 = EnabledTransition<StaticSendContentState, HistoryId>(
            StaticSendContentState.Viewing,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 1, as the microstep reads it.
        val transitionViewingAt1 = EnabledTransition<StaticSendContentState, HistoryId>(
            StaticSendContentState.Viewing,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 2, as the microstep reads it.
        val transitionViewingAt2 = EnabledTransition<StaticSendContentState, HistoryId>(
            StaticSendContentState.Viewing,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: viewing's transition 3, as the microstep reads it.
        val transitionViewingAt3 = EnabledTransition<StaticSendContentState, HistoryId>(
            StaticSendContentState.Viewing,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticSendContentState? = when (stateId) {
        "viewing" -> StaticSendContentState.Viewing
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticSendContentState): String = when (state) {
        is StaticSendContentState.Viewing -> "viewing"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticSendContentState): Int = when (state) {
        is StaticSendContentState.Viewing -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticSendContentEvent? = when (name) {
        "bump" -> StaticSendContentEvent.Bump
        "error.execution" -> StaticSendContentEvent.Error.Execution
        "send.record" -> StaticSendContentEvent.Send.Record
        "view.relayed" -> StaticSendContentEvent.View.Relayed
        "view.shown" -> StaticSendContentEvent.View.Shown
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticSendContentEvent): String? = when (event) {
        is StaticSendContentEvent.Bump -> "bump"
        is StaticSendContentEvent.Error.Execution -> "error.execution"
        is StaticSendContentEvent.Send.Record -> "send.record"
        is StaticSendContentEvent.View.Relayed -> "view.relayed"
        is StaticSendContentEvent.View.Shown -> "view.shown"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticSendContentState, event: StaticSendContentEvent?): EnabledTransition<StaticSendContentState, HistoryId>? = when (state) {
        is StaticSendContentState.Viewing -> firstEnabledTransitionOfViewing(state, event)
    }


    // viewing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfViewing(state: StaticSendContentState, event: StaticSendContentEvent?): EnabledTransition<StaticSendContentState, HistoryId>? = when {
        event is StaticSendContentEvent.Bump -> TransitionsPart0.transitionViewingAt0
        event is StaticSendContentEvent.Send.Record -> TransitionsPart0.transitionViewingAt1
        event is StaticSendContentEvent.View.Shown -> TransitionsPart0.transitionViewingAt2
        event is StaticSendContentEvent.View.Relayed -> TransitionsPart0.transitionViewingAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_send_content.scxml:14 :: _machine
    override fun onEntry(state: StaticSendContentState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticSendContentState.Viewing -> onEntryOfViewing()
        }
    }


    private fun onEntryOfViewing() {
                // SCE-MAP: static_send_content.scxml:28 :: viewing :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_send_content.scxml:14 :: _machine
    override fun onExit(state: StaticSendContentState) {
        when (state) {
            is StaticSendContentState.Viewing -> onExitOfViewing()
        }
    }


    private fun onExitOfViewing() {
                // SCE-MAP: static_send_content.scxml:28 :: viewing :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_send_content.scxml:14 :: _machine
    override fun executeTransitionContent(source: StaticSendContentState, transitionIndex: Int) {
        when (source) {
            is StaticSendContentState.Viewing -> transitionContentOfViewing(transitionIndex)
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
                // SCE-MAP: static_send_content.scxml:29 :: viewing :: _transition_0

            if (try { vShown = vShown.copy(zoom = com.sce.forge.runtime.SceChecked.add(vShown.zoom, 1.toUByte())); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='shown.zoom'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vShown = vShown.copy(layout = StaticSendContentViewModeEnum.WEEK)
    }

    private fun transitionContentOfViewingAt1() {
                // SCE-MAP: static_send_content.scxml:33 :: viewing :: _transition_1


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "layout", (vShown.layout).declaredName)

            putParam(sendPayload, "zoom", (vShown.zoom).toLong())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.2: send to this session's external queue
            send(StaticSendContentEvent.View.Relayed, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfViewingAt2() {
                // SCE-MAP: static_send_content.scxml:38 :: viewing :: _transition_2
                if (pendingViewShownPayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "layout", (pendingViewShownPayload!!.layout).declaredName)

            putParam(sendPayload, "zoom", (pendingViewShownPayload!!.zoom).toLong())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.2: send to this session's external queue
            send(StaticSendContentEvent.View.Relayed, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfViewingAt3() {
                // SCE-MAP: static_send_content.scxml:43 :: viewing :: _transition_3
                if (pendingViewRelayedPayload == null) {
                    return
                }

            vReceived = pendingViewRelayedPayload!!.layout

            vLevel = pendingViewRelayedPayload!!.zoom

            if (try { vRelays = com.sce.forge.runtime.SceChecked.add(vRelays, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendContentEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='relays'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
