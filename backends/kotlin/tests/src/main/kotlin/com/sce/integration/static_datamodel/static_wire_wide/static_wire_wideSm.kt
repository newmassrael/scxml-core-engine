// SCE-GENERATED — DO NOT EDIT
// source-hash: 9f2a635e5f7a8ddcba120bf3baf2b9e10d8691a05cd72c4a3bee287d4fa865a4
// source: static_wire_wide.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_wire_wide.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_wire_wide.scxml:28 :: _machine

package com.sce.integration.static_datamodel.static_wire_wide

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticWireWideState : State {
    data object Relaying : StaticWireWideState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticWireWideEvent : Event {
    sealed interface Error : StaticWireWideEvent {
        data object Execution : Error
    }
    sealed interface Wide : StaticWireWideEvent {
        data object In : Wide
        data object Relayed : Wide
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticWireWidePayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticWireWideWideInPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `wide.in`. Consumers inject it via the `raiseWideIn` seam
// on the machine — they never name this class directly.
data class StaticWireWideWideInPayload(val big: ULong, val small: Long)

// StaticWireWideWideRelayedPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `wide.relayed`. Consumers inject it via the `raiseWideRelayed` seam
// on the machine — they never name this class directly.
data class StaticWireWideWideRelayedPayload(val big: ULong, val small: Long)


// --- State Machine (W3C SCXML) ---

class StaticWireWideStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticWireWideState, StaticWireWideEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticWireWideEvent> = setOf(
        StaticWireWideEvent.Wide.In,
        StaticWireWideEvent.Wide.Relayed,
    )

    override fun tracesEventData(event: StaticWireWideEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `low` datamodel variable, published (`sce:direction="out"`). */
    private var vLow: ULong = 0.toULong()

    /** What the published `low` holds. */
    val low: ULong get() = vLow
    /** W3C SCXML 5.2: the `smallLow` datamodel variable, published (`sce:direction="out"`). */
    private var vSmallLow: Long = 0

    /** What the published `smallLow` holds. */
    val smallLow: Long get() = vSmallLow
    /** W3C SCXML 5.2: the `large` datamodel variable, published (`sce:direction="out"`). */
    private var vLarge: Boolean = false

    /** What the published `large` holds. */
    val large: Boolean get() = vLarge
    /** W3C SCXML 5.2: the `negative` datamodel variable, published (`sce:direction="out"`). */
    private var vNegative: Boolean = false

    /** What the published `negative` holds. */
    val negative: Boolean get() = vNegative
    /** W3C SCXML 5.2: the `relays` datamodel variable, published (`sce:direction="out"`). */
    private var vRelays: UInt = 0.toUInt()

    /** What the published `relays` holds. */
    val relays: UInt get() = vRelays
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
        var low: ULong? = null
        var smallLow: Long? = null
        var large: Boolean? = null
        var negative: Boolean? = null
        var relays: UInt? = null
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
        vLow = params.low ?: (0.toULong())
        vSmallLow = params.smallLow ?: (0)
        vLarge = params.large ?: (false)
        vNegative = params.negative ?: (false)
        vRelays = params.relays ?: (0.toUInt())
        vRefusals = params.refusals ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val low: ULong,
        val smallLow: Long,
        val large: Boolean,
        val negative: Boolean,
        val relays: UInt,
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
        val configuration: Set<StaticWireWideState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        low = vLow,
        smallLow = vSmallLow,
        large = vLarge,
        negative = vNegative,
        relays = vRelays,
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
        first = "e5c2a79f4a67f967a86bc7c09af85d1e1482468f8ce173db72d9c3e90c6c7fbf",
        revised = "e5554aa626dd97594f1f67371b7e9975e5ac74460f1206f3003d8988dbbfdf93",
        format2First = "e5c2a79f4a67f967a86bc7c09af85d1e1482468f8ce173db72d9c3e90c6c7fbf",
        format2Revised = "e5554aa626dd97594f1f67371b7e9975e5ac74460f1206f3003d8988dbbfdf93",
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
        variables += "low" to SavedValues.of(vLow)
        variables += "smallLow" to SavedValues.of(vSmallLow)
        variables += "large" to SavedValues.of(vLarge)
        variables += "negative" to SavedValues.of(vNegative)
        variables += "relays" to SavedValues.of(vRelays)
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
        vLow = SavedValues.uint64(savedGrown.variable("low"), "low")
        vSmallLow = SavedValues.int64(savedGrown.variable("smallLow"), "smallLow")
        vLarge = SavedValues.bool(savedGrown.variable("large"), "large")
        vNegative = SavedValues.bool(savedGrown.variable("negative"), "negative")
        vRelays = SavedValues.uint32(savedGrown.variable("relays"), "relays")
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
        SavedValues.uint64(savedGrown.variable("low"), "low")
        SavedValues.int64(savedGrown.variable("smallLow"), "smallLow")
        SavedValues.bool(savedGrown.variable("large"), "large")
        SavedValues.bool(savedGrown.variable("negative"), "negative")
        SavedValues.uint32(savedGrown.variable("relays"), "relays")
        SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingWideInPayload: StaticWireWideWideInPayload? = null
    private var pendingWideRelayedPayload: StaticWireWideWideRelayedPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticWireWideEvent, metadata: EventMetadata) {
        pendingWideInPayload = null
        pendingWideRelayedPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticWireWideWideInPayload -> pendingWideInPayload = tp
            is StaticWireWideWideRelayedPayload -> pendingWideRelayedPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticWireWideEvent.Wide.In) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingWideInPayload = StaticWireWideWideInPayload(fields.uint64("big"), fields.int64("small"))
                } else if (event == StaticWireWideEvent.Wide.Relayed) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingWideRelayedPayload = StaticWireWideWideRelayedPayload(fields.uint64("big"), fields.int64("small"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `wide.in` — binds the event name and the payload field values in one call.
    fun raiseWideIn(big: ULong, small: Long) {
        send(
            StaticWireWideEvent.Wide.In,
            EventMetadata(
                type = "external",
                typedPayload = StaticWireWideWideInPayload(big, small),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("big" to big, "small" to small))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `wide.relayed` — binds the event name and the payload field values in one call.
    fun raiseWideRelayed(big: ULong, small: Long) {
        send(
            StaticWireWideEvent.Wide.Relayed,
            EventMetadata(
                type = "external",
                typedPayload = StaticWireWideWideRelayedPayload(big, small),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("big" to big, "small" to small))
            )
        )
    }


    override val initialState: StaticWireWideState = StaticWireWideState.Relaying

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
    override val documentInitialTargets: List<EntryTarget<StaticWireWideState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticWireWideState, HistoryId>> =
            listOf(StateTarget(StaticWireWideState.Relaying))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: relaying's transition 0, as the microstep reads it.
        val transitionRelayingAt0 = EnabledTransition<StaticWireWideState, HistoryId>(
            StaticWireWideState.Relaying,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: relaying's transition 1, as the microstep reads it.
        val transitionRelayingAt1 = EnabledTransition<StaticWireWideState, HistoryId>(
            StaticWireWideState.Relaying,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: relaying's transition 2, as the microstep reads it.
        val transitionRelayingAt2 = EnabledTransition<StaticWireWideState, HistoryId>(
            StaticWireWideState.Relaying,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticWireWideState? = when (stateId) {
        "relaying" -> StaticWireWideState.Relaying
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticWireWideState): String = when (state) {
        is StaticWireWideState.Relaying -> "relaying"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticWireWideState): Int = when (state) {
        is StaticWireWideState.Relaying -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticWireWideEvent? = when (name) {
        "error.execution" -> StaticWireWideEvent.Error.Execution
        "wide.in" -> StaticWireWideEvent.Wide.In
        "wide.relayed" -> StaticWireWideEvent.Wide.Relayed
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticWireWideEvent): String? = when (event) {
        is StaticWireWideEvent.Error.Execution -> "error.execution"
        is StaticWireWideEvent.Wide.In -> "wide.in"
        is StaticWireWideEvent.Wide.Relayed -> "wide.relayed"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticWireWideState, event: StaticWireWideEvent?): EnabledTransition<StaticWireWideState, HistoryId>? = when (state) {
        is StaticWireWideState.Relaying -> firstEnabledTransitionOfRelaying(state, event)
    }


    // relaying's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRelaying(state: StaticWireWideState, event: StaticWireWideEvent?): EnabledTransition<StaticWireWideState, HistoryId>? = when {
        event is StaticWireWideEvent.Wide.In -> TransitionsPart0.transitionRelayingAt0
        event is StaticWireWideEvent.Wide.Relayed -> TransitionsPart0.transitionRelayingAt1
        event is StaticWireWideEvent.Error.Execution -> TransitionsPart0.transitionRelayingAt2
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_wire_wide.scxml:28 :: _machine
    override fun onEntry(state: StaticWireWideState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticWireWideState.Relaying -> onEntryOfRelaying()
        }
    }


    private fun onEntryOfRelaying() {
                // SCE-MAP: static_wire_wide.scxml:40 :: relaying :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_wire_wide.scxml:28 :: _machine
    override fun onExit(state: StaticWireWideState) {
        when (state) {
            is StaticWireWideState.Relaying -> onExitOfRelaying()
        }
    }


    private fun onExitOfRelaying() {
                // SCE-MAP: static_wire_wide.scxml:40 :: relaying :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_wire_wide.scxml:28 :: _machine
    override fun executeTransitionContent(source: StaticWireWideState, transitionIndex: Int) {
        when (source) {
            is StaticWireWideState.Relaying -> transitionContentOfRelaying(transitionIndex)
        }
    }


    // The content of `relaying`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfRelaying(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfRelayingAt0()
            1 -> transitionContentOfRelayingAt1()
            2 -> transitionContentOfRelayingAt2()
            else -> {}
        }
    }


    private fun transitionContentOfRelayingAt0() {
                // SCE-MAP: static_wire_wide.scxml:41 :: relaying :: _transition_0
                if (pendingWideInPayload == null) {
                    return
                }


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "big", (pendingWideInPayload!!.big).toString())

            try {
                putParam(sendPayload, "small", (com.sce.forge.runtime.SceChecked.sub(pendingWideInPayload!!.small, 1)).toString())
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                // docs/adr/0167, D1: a value that cannot be computed refuses the event
                // whole: one error, nothing delivered, and the error ends the block
                // (W3C SCXML 6.2, 4.9).
                raisePlatformError(StaticWireWideEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> <param name='small'> could not be computed, so the event is not sent", "__send_0")
                return@send true
            }

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.2: send to this session's external queue
            send(StaticWireWideEvent.Wide.Relayed, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfRelayingAt1() {
                // SCE-MAP: static_wire_wide.scxml:47 :: relaying :: _transition_1
                if (pendingWideRelayedPayload == null) {
                    return
                }

            vLow = pendingWideRelayedPayload!!.big % 1000.toULong()

            vLarge = pendingWideRelayedPayload!!.big > 9007199254740992.toULong()

            vSmallLow = pendingWideRelayedPayload!!.small % 1000

            vNegative = pendingWideRelayedPayload!!.small < 0

            if (try { vRelays = com.sce.forge.runtime.SceChecked.add(vRelays, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticWireWideEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='relays'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfRelayingAt2() {
                // SCE-MAP: static_wire_wide.scxml:54 :: relaying :: _transition_2

            if (try { vRefusals = com.sce.forge.runtime.SceChecked.add(vRefusals, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticWireWideEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='refusals'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
