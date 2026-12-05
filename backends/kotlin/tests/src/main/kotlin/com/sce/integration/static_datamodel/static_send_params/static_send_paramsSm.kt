// SCE-GENERATED — DO NOT EDIT
// source-hash: 0b43653e9d621d6e7ba1d6e1eb6c3dffc514c7ad35a7db8875d6394705164daa
// source: static_send_params.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_send_params.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_send_params.scxml:22 :: _machine

package com.sce.integration.static_datamodel.static_send_params

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticSendParamsState : State {
    data object Idle : StaticSendParamsState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticSendParamsEvent : Event {
    data object Bad : StaticSendParamsEvent
    data object Echo : StaticSendParamsEvent
    sealed interface Error : StaticSendParamsEvent {
        data object Execution : Error
    }
    data object Go : StaticSendParamsEvent
    data object Partial : StaticSendParamsEvent
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticSendParamsPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticSendParamsEchoPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `echo`. Consumers inject it via the `raiseEcho` seam
// on the machine — they never name this class directly.
data class StaticSendParamsEchoPayload(val total: UInt, val ok: Boolean, val tag: String)

// StaticSendParamsPartialPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `partial`. Consumers inject it via the `raisePartial` seam
// on the machine — they never name this class directly.
data class StaticSendParamsPartialPayload(val total: UInt, val part: UByte)


// --- State Machine (W3C SCXML) ---

class StaticSendParamsStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticSendParamsState, StaticSendParamsEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticSendParamsEvent> = setOf(
        StaticSendParamsEvent.Echo,
        StaticSendParamsEvent.Partial,
    )

    override fun tracesEventData(event: StaticSendParamsEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `count` datamodel variable, the machine's own. */
    private var vCount: UInt = 3.toUInt()
    /** W3C SCXML 5.2: the `small` datamodel variable, the machine's own. */
    private var vSmall: UByte = 250.toUByte()
    /** W3C SCXML 5.2: the `label` datamodel variable, the machine's own. */
    private var vLabel: String = "tally"
    /** W3C SCXML 5.2: the `total` datamodel variable, published (`sce:direction="out"`). */
    private var vTotal: UInt = 0.toUInt()

    /** What the published `total` holds. */
    val total: UInt get() = vTotal
    /** W3C SCXML 5.2: the `ok` datamodel variable, published (`sce:direction="out"`). */
    private var vOk: Boolean = false

    /** What the published `ok` holds. */
    val ok: Boolean get() = vOk
    /** W3C SCXML 5.2: the `tag` datamodel variable, published (`sce:direction="out"`). */
    private var vTag: String = ""

    /** What the published `tag` holds. */
    val tag: String get() = vTag
    /** W3C SCXML 5.2: the `partialTotal` datamodel variable, published (`sce:direction="out"`). */
    private var vPartialTotal: UInt = 0.toUInt()

    /** What the published `partialTotal` holds. */
    val partialTotal: UInt get() = vPartialTotal
    /** W3C SCXML 5.2: the `partialPart` datamodel variable, the machine's own. */
    private var vPartialPart: UByte = 0.toUByte()
    /** W3C SCXML 5.2: the `refusals` datamodel variable, published (`sce:direction="out"`). */
    private var vRefusals: UInt = 0.toUInt()

    /** What the published `refusals` holds. */
    val refusals: UInt get() = vRefusals
    /** W3C SCXML 5.2: the `followed` datamodel variable, published (`sce:direction="out"`). */
    private var vFollowed: UInt = 0.toUInt()

    /** What the published `followed` holds. */
    val followed: UInt get() = vFollowed

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var count: UInt? = null
        var small: UByte? = null
        var label: String? = null
        var total: UInt? = null
        var ok: Boolean? = null
        var tag: String? = null
        var partialTotal: UInt? = null
        var partialPart: UByte? = null
        var refusals: UInt? = null
        var followed: UInt? = null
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
        vCount = params.count ?: (3.toUInt())
        vSmall = params.small ?: (250.toUByte())
        vLabel = params.label ?: ("tally")
        vTotal = params.total ?: (0.toUInt())
        vOk = params.ok ?: (false)
        vTag = params.tag ?: ("")
        vPartialTotal = params.partialTotal ?: (0.toUInt())
        vPartialPart = params.partialPart ?: (0.toUByte())
        vRefusals = params.refusals ?: (0.toUInt())
        vFollowed = params.followed ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val total: UInt,
        val ok: Boolean,
        val tag: String,
        val partialTotal: UInt,
        val refusals: UInt,
        val followed: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticSendParamsState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        total = vTotal,
        ok = vOk,
        tag = vTag,
        partialTotal = vPartialTotal,
        refusals = vRefusals,
        followed = vFollowed,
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
        first = "7ff5edf61f0ee4df947c1286ae2bec73558b1b23bfd17d8e5957632bb597361c",
        revised = "fa2845fe58593dc9046f07cae8c10baef71afdeb5b42650415144e9373635a30",
        format2First = "7ff5edf61f0ee4df947c1286ae2bec73558b1b23bfd17d8e5957632bb597361c",
        format2Revised = "fa2845fe58593dc9046f07cae8c10baef71afdeb5b42650415144e9373635a30",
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
        variables += "count" to SavedValues.of(vCount)
        variables += "small" to SavedValues.of(vSmall)
        variables += "label" to SavedValues.of(vLabel)
        variables += "total" to SavedValues.of(vTotal)
        variables += "ok" to SavedValues.of(vOk)
        variables += "tag" to SavedValues.of(vTag)
        variables += "partialTotal" to SavedValues.of(vPartialTotal)
        variables += "partialPart" to SavedValues.of(vPartialPart)
        variables += "refusals" to SavedValues.of(vRefusals)
        variables += "followed" to SavedValues.of(vFollowed)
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
        vCount = SavedValues.uint32(savedGrown.variable("count"), "count")
        vSmall = SavedValues.uint8(savedGrown.variable("small"), "small")
        vLabel = SavedValues.string(savedGrown.variable("label"), "label", 16)
        vTotal = SavedValues.uint32(savedGrown.variable("total"), "total")
        vOk = SavedValues.bool(savedGrown.variable("ok"), "ok")
        vTag = SavedValues.string(savedGrown.variable("tag"), "tag", 16)
        vPartialTotal = SavedValues.uint32(savedGrown.variable("partialTotal"), "partialTotal")
        vPartialPart = SavedValues.uint8(savedGrown.variable("partialPart"), "partialPart")
        vRefusals = SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
        vFollowed = SavedValues.uint32(savedGrown.variable("followed"), "followed")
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
        SavedValues.uint32(savedGrown.variable("count"), "count")
        SavedValues.uint8(savedGrown.variable("small"), "small")
        SavedValues.string(savedGrown.variable("label"), "label", 16)
        SavedValues.uint32(savedGrown.variable("total"), "total")
        SavedValues.bool(savedGrown.variable("ok"), "ok")
        SavedValues.string(savedGrown.variable("tag"), "tag", 16)
        SavedValues.uint32(savedGrown.variable("partialTotal"), "partialTotal")
        SavedValues.uint8(savedGrown.variable("partialPart"), "partialPart")
        SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
        SavedValues.uint32(savedGrown.variable("followed"), "followed")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingEchoPayload: StaticSendParamsEchoPayload? = null
    private var pendingPartialPayload: StaticSendParamsPartialPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticSendParamsEvent, metadata: EventMetadata) {
        pendingEchoPayload = null
        pendingPartialPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticSendParamsEchoPayload -> pendingEchoPayload = tp
            is StaticSendParamsPartialPayload -> pendingPartialPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticSendParamsEvent.Echo) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingEchoPayload = StaticSendParamsEchoPayload(fields.uint32("total"), fields.boolean("ok"), fields.string("tag", 32))
                } else if (event == StaticSendParamsEvent.Partial) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingPartialPayload = StaticSendParamsPartialPayload(fields.uint32("total"), fields.uint8("part"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `echo` — binds the event name and the payload field values in one call.
    fun raiseEcho(total: UInt, ok: Boolean, tag: String) {
        send(
            StaticSendParamsEvent.Echo,
            EventMetadata(
                type = "external",
                typedPayload = StaticSendParamsEchoPayload(total, ok, tag),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("total" to total, "ok" to ok, "tag" to tag))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `partial` — binds the event name and the payload field values in one call.
    fun raisePartial(total: UInt, part: UByte) {
        send(
            StaticSendParamsEvent.Partial,
            EventMetadata(
                type = "external",
                typedPayload = StaticSendParamsPartialPayload(total, part),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("total" to total, "part" to part))
            )
        )
    }


    override val initialState: StaticSendParamsState = StaticSendParamsState.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticSendParamsState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticSendParamsState, HistoryId>> =
            listOf(StateTarget(StaticSendParamsState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticSendParamsState, HistoryId>(
            StaticSendParamsState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticSendParamsState, HistoryId>(
            StaticSendParamsState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticSendParamsState, HistoryId>(
            StaticSendParamsState.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticSendParamsState, HistoryId>(
            StaticSendParamsState.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 4, as the microstep reads it.
        val transitionIdleAt4 = EnabledTransition<StaticSendParamsState, HistoryId>(
            StaticSendParamsState.Idle,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticSendParamsState? = when (stateId) {
        "idle" -> StaticSendParamsState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticSendParamsState): String = when (state) {
        is StaticSendParamsState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticSendParamsState): Int = when (state) {
        is StaticSendParamsState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticSendParamsEvent? = when (name) {
        "bad" -> StaticSendParamsEvent.Bad
        "echo" -> StaticSendParamsEvent.Echo
        "error.execution" -> StaticSendParamsEvent.Error.Execution
        "go" -> StaticSendParamsEvent.Go
        "partial" -> StaticSendParamsEvent.Partial
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticSendParamsEvent): String? = when (event) {
        is StaticSendParamsEvent.Bad -> "bad"
        is StaticSendParamsEvent.Echo -> "echo"
        is StaticSendParamsEvent.Error.Execution -> "error.execution"
        is StaticSendParamsEvent.Go -> "go"
        is StaticSendParamsEvent.Partial -> "partial"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticSendParamsState, event: StaticSendParamsEvent?): EnabledTransition<StaticSendParamsState, HistoryId>? = when (state) {
        is StaticSendParamsState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticSendParamsState, event: StaticSendParamsEvent?): EnabledTransition<StaticSendParamsState, HistoryId>? = when {
        event is StaticSendParamsEvent.Go -> TransitionsPart0.transitionIdleAt0
        event is StaticSendParamsEvent.Bad -> TransitionsPart0.transitionIdleAt1
        event is StaticSendParamsEvent.Echo -> TransitionsPart0.transitionIdleAt2
        event is StaticSendParamsEvent.Partial -> TransitionsPart0.transitionIdleAt3
        event is StaticSendParamsEvent.Error.Execution -> TransitionsPart0.transitionIdleAt4
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_send_params.scxml:22 :: _machine
    override fun onEntry(state: StaticSendParamsState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticSendParamsState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_send_params.scxml:38 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_send_params.scxml:22 :: _machine
    override fun onExit(state: StaticSendParamsState) {
        when (state) {
            is StaticSendParamsState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_send_params.scxml:38 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_send_params.scxml:22 :: _machine
    override fun executeTransitionContent(source: StaticSendParamsState, transitionIndex: Int) {
        when (source) {
            is StaticSendParamsState.Idle -> transitionContentOfIdle(transitionIndex)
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
                // SCE-MAP: static_send_params.scxml:39 :: idle :: _transition_0


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            try {
                putParam(sendPayload, "total", (com.sce.forge.runtime.SceChecked.mul(vCount, 2.toUInt())).toLong())
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                // docs/adr/0167, D1: a value that cannot be computed refuses the event
                // whole: one error, nothing delivered, and the error ends the block
                // (W3C SCXML 6.2, 4.9).
                raisePlatformError(StaticSendParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> <param name='total'> could not be computed, so the event is not sent", "__send_0")
                return@send true
            }

            putParam(sendPayload, "ok", vCount > 2.toUInt())

            putParam(sendPayload, "tag", vLabel)

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.2: send to this session's external queue
            send(StaticSendParamsEvent.Echo, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_send_params.scxml:46 :: idle :: _transition_1


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            try {
                putParam(sendPayload, "total", (com.sce.forge.runtime.SceChecked.mul(vCount, 2.toUInt())).toLong())
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                // docs/adr/0167, D1: a value that cannot be computed refuses the event
                // whole: one error, nothing delivered, and the error ends the block
                // (W3C SCXML 6.2, 4.9).
                raisePlatformError(StaticSendParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> <param name='total'> could not be computed, so the event is not sent", "__send_1")
                return@send true
            }

            try {
                putParam(sendPayload, "part", (com.sce.forge.runtime.SceChecked.add(vSmall, vSmall)).toLong())
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                // docs/adr/0167, D1: a value that cannot be computed refuses the event
                // whole: one error, nothing delivered, and the error ends the block
                // (W3C SCXML 6.2, 4.9).
                raisePlatformError(StaticSendParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> <param name='part'> could not be computed, so the event is not sent", "__send_1")
                return@send true
            }

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.2: send to this session's external queue
            send(StaticSendParamsEvent.Partial, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)

            if (try { vFollowed = com.sce.forge.runtime.SceChecked.add(vFollowed, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='followed'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_send_params.scxml:53 :: idle :: _transition_2
                if (pendingEchoPayload == null) {
                    return
                }

            vTotal = pendingEchoPayload!!.total

            vOk = pendingEchoPayload!!.ok

            if (try { vTag = com.sce.forge.runtime.SceChecked.bounded(pendingEchoPayload!!.tag, 16); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='tag'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_send_params.scxml:58 :: idle :: _transition_3
                if (pendingPartialPayload == null) {
                    return
                }

            vPartialPart = pendingPartialPayload!!.part

            vPartialTotal = pendingPartialPayload!!.total
    }

    private fun transitionContentOfIdleAt4() {
                // SCE-MAP: static_send_params.scxml:62 :: idle :: _transition_4

            if (try { vRefusals = com.sce.forge.runtime.SceChecked.add(vRefusals, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='refusals'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
