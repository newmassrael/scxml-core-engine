// SCE-GENERATED — DO NOT EDIT
// source-hash: e97ec3e6d1c367a0c663d1c7c71f59481bfb85916d89e138dc5082e8de2f7298
// source: static_record_bytes.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_record_bytes.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_record_bytes.scxml:26 :: _machine

package com.sce.integration.static_datamodel.static_record_bytes

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticRecordBytesState : State {
    data object Idle : StaticRecordBytesState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticRecordBytesEvent : Event {
    data object Check : StaticRecordBytesEvent
    sealed interface Error : StaticRecordBytesEvent {
        data object Execution : Error
    }
    data object Fill : StaticRecordBytesEvent
    data object Forget : StaticRecordBytesEvent
    data object FromSpare : StaticRecordBytesEvent
    data object Keep : StaticRecordBytesEvent
    data object Lead : StaticRecordBytesEvent
    data object LongSpare : StaticRecordBytesEvent
    data object Measure : StaticRecordBytesEvent
    data object Other : StaticRecordBytesEvent
    data object Peek : StaticRecordBytesEvent
    data object Reset : StaticRecordBytesEvent
    data object Take : StaticRecordBytesEvent
    data object Takelast : StaticRecordBytesEvent
    data object Tally : StaticRecordBytesEvent
    data object ToSpare : StaticRecordBytesEvent
    data object Toowide : StaticRecordBytesEvent
    data object Width : StaticRecordBytesEvent
}
// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: a `record:Framed` datamodel value. */
data class StaticRecordBytesFramedRecord(val sensor: UByte, val frame: ByteArray) {
    /** This value as a saved state writes it. */
    fun toSaved(): Any = linkedMapOf("sensor" to SavedValues.of(sensor), "frame" to SavedValues.of(frame))

    override fun equals(other: Any?): Boolean =
        other is StaticRecordBytesFramedRecord && sensor == other.sensor && frame.contentEquals(other.frame)

    override fun hashCode(): Int = 31 * (31 * (0) + sensor.hashCode()) + frame.contentHashCode()

    /** This value with a copy of each byte string, which a host may write into. */
    fun detached(): StaticRecordBytesFramedRecord = copy(frame = frame.copyOf())

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticRecordBytesFramedRecord = StaticRecordBytesFramedRecord(sensor = SavedValues.uint8(SavedValues.field(value, what, "sensor"), "$what.sensor"), frame = SavedValues.bytes(SavedValues.field(value, what, "frame"), "$what.frame", 8))
    }
}
// --- State Machine (W3C SCXML) ---

class StaticRecordBytesStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticRecordBytesState, StaticRecordBytesEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `last` datamodel variable, published (`sce:direction="out"`). */
    private var vLast: StaticRecordBytesFramedRecord = StaticRecordBytesFramedRecord(sensor = 1.toUByte(), frame = "ab".toByteArray())

    /** What the published `last` holds. */
    val last: StaticRecordBytesFramedRecord get() = vLast.detached()
    /** W3C SCXML 5.2: the `spare` datamodel variable, published (`sce:direction="out"`). */
    private var vSpare: ByteArray = "hello".toByteArray()

    /** What the published `spare` holds. */
    val spare: ByteArray get() = vSpare.copyOf()
    /** W3C SCXML 5.2: the `frames` datamodel variable, published (`sce:direction="out"`). */
    private var vFrames: List<StaticRecordBytesFramedRecord> = emptyList()

    /** What the published `frames` holds. */
    val frames: List<StaticRecordBytesFramedRecord> get() = vFrames.map { it.detached() }
    /** W3C SCXML 5.2: the `size` datamodel variable, published (`sce:direction="out"`). */
    private var vSize: UInt = 0.toUInt()

    /** What the published `size` holds. */
    val size: UInt get() = vSize
    /** W3C SCXML 5.2: the `matches` datamodel variable, published (`sce:direction="out"`). */
    private var vMatches: UInt = 0.toUInt()

    /** What the published `matches` holds. */
    val matches: UInt get() = vMatches
    /** W3C SCXML 5.2: the `misses` datamodel variable, published (`sce:direction="out"`). */
    private var vMisses: UInt = 0.toUInt()

    /** What the published `misses` holds. */
    val misses: UInt get() = vMisses
    /** W3C SCXML 5.2: the `leads` datamodel variable, published (`sce:direction="out"`). */
    private var vLeads: UInt = 0.toUInt()

    /** What the published `leads` holds. */
    val leads: UInt get() = vLeads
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
        var size: UInt? = null
        var matches: UInt? = null
        var misses: UInt? = null
        var leads: UInt? = null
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
        vLast = StaticRecordBytesFramedRecord(sensor = 1.toUByte(), frame = "ab".toByteArray())
        vSpare = "hello".toByteArray()
        vFrames = emptyList()
        vSize = params.size ?: (0.toUInt())
        vMatches = params.matches ?: (0.toUInt())
        vMisses = params.misses ?: (0.toUInt())
        vLeads = params.leads ?: (0.toUInt())
        vErrors = params.errors ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val last: StaticRecordBytesFramedRecord,
        val spare: ByteArray,
        val frames: List<StaticRecordBytesFramedRecord>,
        val size: UInt,
        val matches: UInt,
        val misses: UInt,
        val leads: UInt,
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
        val configuration: Set<StaticRecordBytesState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        last = vLast.detached(),
        spare = vSpare.copyOf(),
        frames = vFrames.map { it.detached() },
        size = vSize,
        matches = vMatches,
        misses = vMisses,
        leads = vLeads,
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
        first = "0f24f88f0f95e9cba72cf2c8194a035f79adde795a2ee38234a238dd2ed59cb8",
        revised = "a4673fed412eef9b82de968dadba304e219c25bfc193ba1b4a9a8579adf08aab",
        format2First = "0f24f88f0f95e9cba72cf2c8194a035f79adde795a2ee38234a238dd2ed59cb8",
        format2Revised = "a4673fed412eef9b82de968dadba304e219c25bfc193ba1b4a9a8579adf08aab",
        records = listOf(
            RecordLineage(
                event = "framed.taken",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                widened = listOf(
                ),
                holders = listOf(
                    RecordHolder("last", false),
                    RecordHolder("frames", true),
                ),
            ),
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
        variables += "spare" to SavedValues.of(vSpare)
        variables += "frames" to SavedValues.list(vFrames) { it.toSaved() }
        variables += "size" to SavedValues.of(vSize)
        variables += "matches" to SavedValues.of(vMatches)
        variables += "misses" to SavedValues.of(vMisses)
        variables += "leads" to SavedValues.of(vLeads)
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
        vLast = StaticRecordBytesFramedRecord.fromSaved(savedGrown.variable("last"), "last")
        vSpare = SavedValues.bytes(savedGrown.variable("spare"), "spare", 16)
        vFrames = SavedValues.list(savedGrown.variable("frames"), "frames", 3) { e, w -> StaticRecordBytesFramedRecord.fromSaved(e, w) }
        vSize = SavedValues.uint32(savedGrown.variable("size"), "size")
        vMatches = SavedValues.uint32(savedGrown.variable("matches"), "matches")
        vMisses = SavedValues.uint32(savedGrown.variable("misses"), "misses")
        vLeads = SavedValues.uint32(savedGrown.variable("leads"), "leads")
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
        StaticRecordBytesFramedRecord.fromSaved(savedGrown.variable("last"), "last")
        SavedValues.bytes(savedGrown.variable("spare"), "spare", 16)
        SavedValues.list(savedGrown.variable("frames"), "frames", 3) { e, w -> StaticRecordBytesFramedRecord.fromSaved(e, w) }
        SavedValues.uint32(savedGrown.variable("size"), "size")
        SavedValues.uint32(savedGrown.variable("matches"), "matches")
        SavedValues.uint32(savedGrown.variable("misses"), "misses")
        SavedValues.uint32(savedGrown.variable("leads"), "leads")
        SavedValues.uint32(savedGrown.variable("errors"), "errors")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticRecordBytesState = StaticRecordBytesState.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticRecordBytesState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticRecordBytesState, HistoryId>> =
            listOf(StateTarget(StaticRecordBytesState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 4, as the microstep reads it.
        val transitionIdleAt4 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 5, as the microstep reads it.
        val transitionIdleAt5 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 6, as the microstep reads it.
        val transitionIdleAt6 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 7, as the microstep reads it.
        val transitionIdleAt7 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            7,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 8, as the microstep reads it.
        val transitionIdleAt8 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            8,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 9, as the microstep reads it.
        val transitionIdleAt9 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            9,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 10, as the microstep reads it.
        val transitionIdleAt10 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            10,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 11, as the microstep reads it.
        val transitionIdleAt11 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            11,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 12, as the microstep reads it.
        val transitionIdleAt12 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            12,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 13, as the microstep reads it.
        val transitionIdleAt13 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            13,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 14, as the microstep reads it.
        val transitionIdleAt14 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            14,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 15, as the microstep reads it.
        val transitionIdleAt15 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            15,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 16, as the microstep reads it.
        val transitionIdleAt16 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            16,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 17, as the microstep reads it.
        val transitionIdleAt17 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            17,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 18, as the microstep reads it.
        val transitionIdleAt18 = EnabledTransition<StaticRecordBytesState, HistoryId>(
            StaticRecordBytesState.Idle,
            emptyList(),
            18,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticRecordBytesState? = when (stateId) {
        "idle" -> StaticRecordBytesState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticRecordBytesState): String = when (state) {
        is StaticRecordBytesState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticRecordBytesState): Int = when (state) {
        is StaticRecordBytesState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticRecordBytesEvent? = when (name) {
        "check" -> StaticRecordBytesEvent.Check
        "error.execution" -> StaticRecordBytesEvent.Error.Execution
        "fill" -> StaticRecordBytesEvent.Fill
        "forget" -> StaticRecordBytesEvent.Forget
        "from_spare" -> StaticRecordBytesEvent.FromSpare
        "keep" -> StaticRecordBytesEvent.Keep
        "lead" -> StaticRecordBytesEvent.Lead
        "long_spare" -> StaticRecordBytesEvent.LongSpare
        "measure" -> StaticRecordBytesEvent.Measure
        "other" -> StaticRecordBytesEvent.Other
        "peek" -> StaticRecordBytesEvent.Peek
        "reset" -> StaticRecordBytesEvent.Reset
        "take" -> StaticRecordBytesEvent.Take
        "takelast" -> StaticRecordBytesEvent.Takelast
        "tally" -> StaticRecordBytesEvent.Tally
        "to_spare" -> StaticRecordBytesEvent.ToSpare
        "toowide" -> StaticRecordBytesEvent.Toowide
        "width" -> StaticRecordBytesEvent.Width
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticRecordBytesEvent): String? = when (event) {
        is StaticRecordBytesEvent.Check -> "check"
        is StaticRecordBytesEvent.Error.Execution -> "error.execution"
        is StaticRecordBytesEvent.Fill -> "fill"
        is StaticRecordBytesEvent.Forget -> "forget"
        is StaticRecordBytesEvent.FromSpare -> "from_spare"
        is StaticRecordBytesEvent.Keep -> "keep"
        is StaticRecordBytesEvent.Lead -> "lead"
        is StaticRecordBytesEvent.LongSpare -> "long_spare"
        is StaticRecordBytesEvent.Measure -> "measure"
        is StaticRecordBytesEvent.Other -> "other"
        is StaticRecordBytesEvent.Peek -> "peek"
        is StaticRecordBytesEvent.Reset -> "reset"
        is StaticRecordBytesEvent.Take -> "take"
        is StaticRecordBytesEvent.Takelast -> "takelast"
        is StaticRecordBytesEvent.Tally -> "tally"
        is StaticRecordBytesEvent.ToSpare -> "to_spare"
        is StaticRecordBytesEvent.Toowide -> "toowide"
        is StaticRecordBytesEvent.Width -> "width"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticRecordBytesState, event: StaticRecordBytesEvent?): EnabledTransition<StaticRecordBytesState, HistoryId>? = when (state) {
        is StaticRecordBytesState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticRecordBytesState, event: StaticRecordBytesEvent?): EnabledTransition<StaticRecordBytesState, HistoryId>? = when {
        event is StaticRecordBytesEvent.Fill -> TransitionsPart0.transitionIdleAt0
        event is StaticRecordBytesEvent.Toowide -> TransitionsPart0.transitionIdleAt1
        event is StaticRecordBytesEvent.Reset -> TransitionsPart0.transitionIdleAt2
        event is StaticRecordBytesEvent.Other -> TransitionsPart0.transitionIdleAt3
        event is StaticRecordBytesEvent.LongSpare -> TransitionsPart0.transitionIdleAt4
        event is StaticRecordBytesEvent.FromSpare -> TransitionsPart0.transitionIdleAt5
        event is StaticRecordBytesEvent.ToSpare -> TransitionsPart0.transitionIdleAt6
        event is StaticRecordBytesEvent.Check && vLast.frame.contentEquals("ab".toByteArray()) -> TransitionsPart0.transitionIdleAt7
        event is StaticRecordBytesEvent.Check && !vLast.frame.contentEquals("ab".toByteArray()) -> TransitionsPart0.transitionIdleAt8
        event is StaticRecordBytesEvent.Measure -> TransitionsPart0.transitionIdleAt9
        event is StaticRecordBytesEvent.Keep -> TransitionsPart0.transitionIdleAt10
        event is StaticRecordBytesEvent.Tally -> TransitionsPart0.transitionIdleAt11
        event is StaticRecordBytesEvent.Peek -> TransitionsPart0.transitionIdleAt12
        event is StaticRecordBytesEvent.Width -> TransitionsPart0.transitionIdleAt13
        event is StaticRecordBytesEvent.Lead && (try { com.sce.forge.runtime.SceChecked.at(vFrames, 0.toLong()).frame.contentEquals("ab".toByteArray()) } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<transition cond='frames[0].frame === 'ab''>: an integer operation overflowed or failed"); false }) -> TransitionsPart0.transitionIdleAt14
        event is StaticRecordBytesEvent.Take -> TransitionsPart0.transitionIdleAt15
        event is StaticRecordBytesEvent.Takelast -> TransitionsPart0.transitionIdleAt16
        event is StaticRecordBytesEvent.Forget -> TransitionsPart0.transitionIdleAt17
        event is StaticRecordBytesEvent.Error.Execution -> TransitionsPart0.transitionIdleAt18
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_record_bytes.scxml:26 :: _machine
    override fun onEntry(state: StaticRecordBytesState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticRecordBytesState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_record_bytes.scxml:42 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_record_bytes.scxml:26 :: _machine
    override fun onExit(state: StaticRecordBytesState) {
        when (state) {
            is StaticRecordBytesState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_record_bytes.scxml:42 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_record_bytes.scxml:26 :: _machine
    override fun executeTransitionContent(source: StaticRecordBytesState, transitionIndex: Int) {
        when (source) {
            is StaticRecordBytesState.Idle -> transitionContentOfIdle(transitionIndex)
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
            5 -> transitionContentOfIdleAt5()
            6 -> transitionContentOfIdleAt6()
            7 -> transitionContentOfIdleAt7()
            8 -> transitionContentOfIdleAt8()
            9 -> transitionContentOfIdleAt9()
            10 -> transitionContentOfIdleAt10()
            11 -> transitionContentOfIdleAt11()
            12 -> transitionContentOfIdleAt12()
            13 -> transitionContentOfIdleAt13()
            14 -> transitionContentOfIdleAt14()
            15 -> transitionContentOfIdleAt15()
            16 -> transitionContentOfIdleAt16()
            17 -> transitionContentOfIdleAt17()
            18 -> transitionContentOfIdleAt18()
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: static_record_bytes.scxml:43 :: idle :: _transition_0

            if (try { vLast = vLast.copy(frame = com.sce.forge.runtime.SceChecked.bounded("abcdefgh".toByteArray(), 8)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='last.frame'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_record_bytes.scxml:46 :: idle :: _transition_1

            if (try { vLast = vLast.copy(frame = com.sce.forge.runtime.SceChecked.bounded("abcdefghi".toByteArray(), 8)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='last.frame'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_record_bytes.scxml:49 :: idle :: _transition_2

            if (try { vLast = vLast.copy(frame = com.sce.forge.runtime.SceChecked.bounded("ab".toByteArray(), 8)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='last.frame'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_record_bytes.scxml:52 :: idle :: _transition_3

            if (try { vLast = vLast.copy(frame = com.sce.forge.runtime.SceChecked.bounded("ba".toByteArray(), 8)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='last.frame'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt4() {
                // SCE-MAP: static_record_bytes.scxml:55 :: idle :: _transition_4

            if (try { vSpare = com.sce.forge.runtime.SceChecked.bounded("abcdefghijklmnop".toByteArray(), 16); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='spare'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt5() {
                // SCE-MAP: static_record_bytes.scxml:58 :: idle :: _transition_5

            if (try { vLast = vLast.copy(frame = com.sce.forge.runtime.SceChecked.bounded(vSpare, 8)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='last.frame'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt6() {
                // SCE-MAP: static_record_bytes.scxml:61 :: idle :: _transition_6

            if (try { vSpare = com.sce.forge.runtime.SceChecked.bounded(vLast.frame, 16); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='spare'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt7() {
                // SCE-MAP: static_record_bytes.scxml:64 :: idle :: _transition_7

            if (try { vMatches = com.sce.forge.runtime.SceChecked.add(vMatches, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='matches'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt8() {
                // SCE-MAP: static_record_bytes.scxml:67 :: idle :: _transition_8

            if (try { vMisses = com.sce.forge.runtime.SceChecked.add(vMisses, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='misses'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt9() {
                // SCE-MAP: static_record_bytes.scxml:70 :: idle :: _transition_9

            vSize = vLast.frame.size.toUInt()
    }

    private fun transitionContentOfIdleAt10() {
                // SCE-MAP: static_record_bytes.scxml:76 :: idle :: _transition_10

            if (if (vFrames.size < 3) { vFrames = vFrames + (vLast); false } else { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<sce:append target='frames'>: the list already holds its capacity of 3"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt11() {
                // SCE-MAP: static_record_bytes.scxml:79 :: idle :: _transition_11


            for (f in vFrames) {

            if (try { vSpare = com.sce.forge.runtime.SceChecked.bounded(f.frame, 16); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='spare'>: an integer operation overflowed or failed"); true }) {
                return
            }
            }
    }

    private fun transitionContentOfIdleAt12() {
                // SCE-MAP: static_record_bytes.scxml:89 :: idle :: _transition_12

            if (try { vSpare = com.sce.forge.runtime.SceChecked.bounded(com.sce.forge.runtime.SceChecked.at(vFrames, 0.toLong()).frame, 16); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='spare'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt13() {
                // SCE-MAP: static_record_bytes.scxml:92 :: idle :: _transition_13

            if (try { vSize = com.sce.forge.runtime.SceChecked.at(vFrames, com.sce.forge.runtime.SceChecked.sub(vFrames.size.toUInt(), 1.toUInt()).toLong()).frame.size.toUInt(); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='size'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt14() {
                // SCE-MAP: static_record_bytes.scxml:95 :: idle :: _transition_14

            if (try { vLeads = com.sce.forge.runtime.SceChecked.add(vLeads, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='leads'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt15() {
                // SCE-MAP: static_record_bytes.scxml:102 :: idle :: _transition_15

            if (try { vLast = com.sce.forge.runtime.SceChecked.at(vFrames, (0).toLong()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='last'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt16() {
                // SCE-MAP: static_record_bytes.scxml:105 :: idle :: _transition_16

            if (try { vLast = com.sce.forge.runtime.SceChecked.at(vFrames, (com.sce.forge.runtime.SceChecked.sub(vFrames.size.toUInt(), 1.toUInt())).toLong()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='last'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt17() {
                // SCE-MAP: static_record_bytes.scxml:108 :: idle :: _transition_17

            vFrames = emptyList()
    }

    private fun transitionContentOfIdleAt18() {
                // SCE-MAP: static_record_bytes.scxml:111 :: idle :: _transition_18

            if (try { vErrors = com.sce.forge.runtime.SceChecked.add(vErrors, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticRecordBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='errors'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
