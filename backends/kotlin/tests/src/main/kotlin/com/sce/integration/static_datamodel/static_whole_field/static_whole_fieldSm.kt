// SCE-GENERATED — DO NOT EDIT
// source-hash: e53a1b5003fdc3c729faabde1f06954ed9da006acc2248317876d4954810f56e
// source: static_whole_field.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_whole_field.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_whole_field.scxml:14 :: _machine
@file:OptIn(ExperimentalUnsignedTypes::class)

package com.sce.integration.static_datamodel.static_whole_field

import com.sce.runtime.*
import com.sce.generated.slot_bits.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticWholeFieldState : State {
    data object Open : StaticWholeFieldState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticWholeFieldEvent : Event {
    sealed interface Error : StaticWholeFieldEvent {
        data object Execution : Error
    }
    sealed interface Grant : StaticWholeFieldEvent {
        data object Keep : Grant
        data object Restore : Grant
        data object Set : Grant
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StaticWholeFieldPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StaticWholeFieldGrantSetPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `grant.set`. Consumers inject it via the `raiseGrantSet` seam
// on the machine — they never name this class directly.
data class StaticWholeFieldGrantSetPayload(val id: UInt, val first: UInt, val second: UInt)


// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: a `record:Grant` value that holds a composed value (docs/adr/0086). */
data class StaticWholeFieldGrantRecord(val id: UInt, val bits: List<UInt>) {
    init {
        com.sce.runtime.ValueBounds.list("bits", bits, 2) { _, _ -> }
    }

    /** What a value is read back from a saved state through (`fromSaved`). */
    companion object
}
/** This value as a saved state writes it. */
fun StaticWholeFieldGrantRecord.toSaved(): Any = linkedMapOf<String, Any?>("id" to SavedValues.of(this.id), "bits" to SavedValues.list(this.bits) { sceSaved0 -> SavedValues.of(sceSaved0) })

/** The value a saved state holds, refused unless it is one. */
fun StaticWholeFieldGrantRecord.Companion.fromSaved(value: Any?, what: String): StaticWholeFieldGrantRecord = StaticWholeFieldGrantRecord(id = SavedValues.uint32(SavedValues.field(value, what, "id"), "$what.id"), bits = SavedValues.list(SavedValues.field(value, what, "bits"), "$what.bits", 2) { sceSaved0, sceWhat0 -> SavedValues.uint32(sceSaved0, sceWhat0) })
// --- State Machine (W3C SCXML) ---

class StaticWholeFieldStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticWholeFieldState, StaticWholeFieldEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<StaticWholeFieldEvent> = setOf(
        StaticWholeFieldEvent.Grant.Set,
    )

    override fun tracesEventData(event: StaticWholeFieldEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `grant` datamodel variable, published (`sce:direction="out"`). */
    private var vGrant: StaticWholeFieldGrantRecord = StaticWholeFieldGrantRecord(id = 0.toUInt(), bits = emptyList())

    /** What the published `grant` holds. */
    val grant: StaticWholeFieldGrantRecord get() = vGrant
    /** W3C SCXML 5.2: the `kept` datamodel variable, published (`sce:direction="out"`). */
    private var vKept: List<UInt> = emptyList()

    /** What the published `kept` holds. */
    val kept: List<UInt> get() = vKept
    /** W3C SCXML 5.2: the `errors` datamodel variable, published (`sce:direction="out"`). */
    private var vErrors: UInt = 0.toUInt()

    /** What the published `errors` holds. */
    val errors: UInt get() = vErrors

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var errors: UInt? = null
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
        vGrant = StaticWholeFieldGrantRecord(id = 0.toUInt(), bits = emptyList())
        vKept = emptyList()
        vErrors = params.errors ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val grant: StaticWholeFieldGrantRecord,
        val kept: List<UInt>,
        val errors: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticWholeFieldState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        grant = vGrant,
        kept = vKept,
        errors = vErrors,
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
        first = "f0ebcbe2d6e3599f1ff0133ba0d0d7c46f3cd6dd9cbb9e4ac803eaff82b528ab",
        revised = "2556d60772dd1a6a1ada88ac2d2238d367cb57e5ef2af8ce765f23c4d9f93613",
        format2First = "f0ebcbe2d6e3599f1ff0133ba0d0d7c46f3cd6dd9cbb9e4ac803eaff82b528ab",
        format2Revised = "2556d60772dd1a6a1ada88ac2d2238d367cb57e5ef2af8ce765f23c4d9f93613",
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
        variables += "grant" to vGrant.toSaved()
        variables += "kept" to SavedValues.list(vKept) { SavedValues.of(it) }
        variables += "errors" to SavedValues.of(vErrors)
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
        vGrant = StaticWholeFieldGrantRecord.fromSaved(savedGrown.variable("grant"), "grant")
        vKept = SavedValues.list(savedGrown.variable("kept"), "kept", 2) { e, w -> SavedValues.uint32(e, w) }
        vErrors = SavedValues.uint32(savedGrown.variable("errors"), "errors")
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
        StaticWholeFieldGrantRecord.fromSaved(savedGrown.variable("grant"), "grant")
        SavedValues.list(savedGrown.variable("kept"), "kept", 2) { e, w -> SavedValues.uint32(e, w) }
        SavedValues.uint32(savedGrown.variable("errors"), "errors")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingGrantSetPayload: StaticWholeFieldGrantSetPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StaticWholeFieldEvent, metadata: EventMetadata) {
        pendingGrantSetPayload = null
        when (val tp = metadata.typedPayload) {
            is StaticWholeFieldGrantSetPayload -> pendingGrantSetPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StaticWholeFieldEvent.Grant.Set) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingGrantSetPayload = StaticWholeFieldGrantSetPayload(fields.uint32("id"), fields.uint32("first"), fields.uint32("second"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `grant.set` — binds the event name and the payload field values in one call.
    fun raiseGrantSet(id: UInt, first: UInt, second: UInt) {
        send(
            StaticWholeFieldEvent.Grant.Set,
            EventMetadata(
                type = "external",
                typedPayload = StaticWholeFieldGrantSetPayload(id, first, second),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("id" to id, "first" to first, "second" to second))
            )
        )
    }


    override val initialState: StaticWholeFieldState = StaticWholeFieldState.Open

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
    override val documentInitialTargets: List<EntryTarget<StaticWholeFieldState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticWholeFieldState, HistoryId>> =
            listOf(StateTarget(StaticWholeFieldState.Open))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: open's transition 0, as the microstep reads it.
        val transitionOpenAt0 = EnabledTransition<StaticWholeFieldState, HistoryId>(
            StaticWholeFieldState.Open,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: open's transition 1, as the microstep reads it.
        val transitionOpenAt1 = EnabledTransition<StaticWholeFieldState, HistoryId>(
            StaticWholeFieldState.Open,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: open's transition 2, as the microstep reads it.
        val transitionOpenAt2 = EnabledTransition<StaticWholeFieldState, HistoryId>(
            StaticWholeFieldState.Open,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: open's transition 3, as the microstep reads it.
        val transitionOpenAt3 = EnabledTransition<StaticWholeFieldState, HistoryId>(
            StaticWholeFieldState.Open,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticWholeFieldState? = when (stateId) {
        "open" -> StaticWholeFieldState.Open
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticWholeFieldState): String = when (state) {
        is StaticWholeFieldState.Open -> "open"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticWholeFieldState): Int = when (state) {
        is StaticWholeFieldState.Open -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticWholeFieldEvent? = when (name) {
        "error.execution" -> StaticWholeFieldEvent.Error.Execution
        "grant.keep" -> StaticWholeFieldEvent.Grant.Keep
        "grant.restore" -> StaticWholeFieldEvent.Grant.Restore
        "grant.set" -> StaticWholeFieldEvent.Grant.Set
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticWholeFieldEvent): String? = when (event) {
        is StaticWholeFieldEvent.Error.Execution -> "error.execution"
        is StaticWholeFieldEvent.Grant.Keep -> "grant.keep"
        is StaticWholeFieldEvent.Grant.Restore -> "grant.restore"
        is StaticWholeFieldEvent.Grant.Set -> "grant.set"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticWholeFieldState, event: StaticWholeFieldEvent?): EnabledTransition<StaticWholeFieldState, HistoryId>? = when (state) {
        is StaticWholeFieldState.Open -> firstEnabledTransitionOfOpen(state, event)
    }


    // open's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfOpen(state: StaticWholeFieldState, event: StaticWholeFieldEvent?): EnabledTransition<StaticWholeFieldState, HistoryId>? = when {
        event is StaticWholeFieldEvent.Grant.Set -> TransitionsPart0.transitionOpenAt0
        event is StaticWholeFieldEvent.Grant.Keep -> TransitionsPart0.transitionOpenAt1
        event is StaticWholeFieldEvent.Grant.Restore -> TransitionsPart0.transitionOpenAt2
        event is StaticWholeFieldEvent.Error.Execution -> TransitionsPart0.transitionOpenAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_whole_field.scxml:14 :: _machine
    override fun onEntry(state: StaticWholeFieldState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticWholeFieldState.Open -> onEntryOfOpen()
        }
    }


    private fun onEntryOfOpen() {
                // SCE-MAP: static_whole_field.scxml:26 :: open :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_whole_field.scxml:14 :: _machine
    override fun onExit(state: StaticWholeFieldState) {
        when (state) {
            is StaticWholeFieldState.Open -> onExitOfOpen()
        }
    }


    private fun onExitOfOpen() {
                // SCE-MAP: static_whole_field.scxml:26 :: open :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_whole_field.scxml:14 :: _machine
    override fun executeTransitionContent(source: StaticWholeFieldState, transitionIndex: Int) {
        when (source) {
            is StaticWholeFieldState.Open -> transitionContentOfOpen(transitionIndex)
        }
    }


    // The content of `open`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfOpen(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfOpenAt0()
            1 -> transitionContentOfOpenAt1()
            2 -> transitionContentOfOpenAt2()
            3 -> transitionContentOfOpenAt3()
            else -> {}
        }
    }


    private fun transitionContentOfOpenAt0() {
                // SCE-MAP: static_whole_field.scxml:27 :: open :: _transition_0
                if (pendingGrantSetPayload == null) {
                    return
                }

            vGrant = vGrant.copy(id = pendingGrantSetPayload!!.id)

            if (try { vGrant = vGrant.copy(bits = com.sce.forge.runtime.SceChecked.within((com.sce.forge.runtime.SceChecked.take(slotBits(pendingGrantSetPayload!!.first, pendingGrantSetPayload!!.second))).toList(), 2)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticWholeFieldEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='grant.bits'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfOpenAt1() {
                // SCE-MAP: static_whole_field.scxml:31 :: open :: _transition_1

            vKept = vGrant.bits
    }

    private fun transitionContentOfOpenAt2() {
                // SCE-MAP: static_whole_field.scxml:34 :: open :: _transition_2

            vGrant = vGrant.copy(bits = vKept)
    }

    private fun transitionContentOfOpenAt3() {
                // SCE-MAP: static_whole_field.scxml:37 :: open :: _transition_3

            vErrors = com.sce.forge.runtime.SceSaturating.add(vErrors, 1.toUInt())
    }
}
