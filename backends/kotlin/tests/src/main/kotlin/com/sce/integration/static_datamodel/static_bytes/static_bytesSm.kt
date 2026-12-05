// SCE-GENERATED — DO NOT EDIT
// source-hash: e3765ecea53ef514056f4a57829383ceab3aedeeba33d319c37a12731ce37336
// source: static_bytes.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_bytes.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_bytes.scxml:25 :: _machine

package com.sce.integration.static_datamodel.static_bytes

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticBytesState : State {
    data object Idle : StaticBytesState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticBytesEvent : Event {
    data object Check : StaticBytesEvent
    data object Copy : StaticBytesEvent
    sealed interface Error : StaticBytesEvent {
        data object Execution : Error
    }
    data object Fill : StaticBytesEvent
    data object Measure : StaticBytesEvent
    data object Other : StaticBytesEvent
    data object Reset : StaticBytesEvent
    data object Toowide : StaticBytesEvent
}
// --- State Machine (W3C SCXML) ---

class StaticBytesStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticBytesState, StaticBytesEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `frame` datamodel variable, published (`sce:direction="out"`). */
    private var vFrame: ByteArray = "ab".toByteArray()

    /** What the published `frame` holds. */
    val frame: ByteArray get() = vFrame.copyOf()
    /** W3C SCXML 5.2: the `tail` datamodel variable, published (`sce:direction="out"`). */
    private var vTail: ByteArray = "xy".toByteArray()

    /** What the published `tail` holds. */
    val tail: ByteArray get() = vTail.copyOf()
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
        vFrame = "ab".toByteArray()
        vTail = "xy".toByteArray()
        vSize = params.size ?: (0.toUInt())
        vMatches = params.matches ?: (0.toUInt())
        vMisses = params.misses ?: (0.toUInt())
        vErrors = params.errors ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val frame: ByteArray,
        val tail: ByteArray,
        val size: UInt,
        val matches: UInt,
        val misses: UInt,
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
        val configuration: Set<StaticBytesState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        frame = vFrame.copyOf(),
        tail = vTail.copyOf(),
        size = vSize,
        matches = vMatches,
        misses = vMisses,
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
        first = "fcf32d76d2b60386c38cfd8fd7745bc78c43607cdef76f053c793de0e1e93351",
        revised = "ee9457b9f547d6f6e940839a148d86a62fc21b6f656ea74ab5d368c162cf3487",
        format2First = "fcf32d76d2b60386c38cfd8fd7745bc78c43607cdef76f053c793de0e1e93351",
        format2Revised = "ee9457b9f547d6f6e940839a148d86a62fc21b6f656ea74ab5d368c162cf3487",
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
        variables += "frame" to SavedValues.of(vFrame)
        variables += "tail" to SavedValues.of(vTail)
        variables += "size" to SavedValues.of(vSize)
        variables += "matches" to SavedValues.of(vMatches)
        variables += "misses" to SavedValues.of(vMisses)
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
        vFrame = SavedValues.bytes(savedGrown.variable("frame"), "frame", 8)
        vTail = SavedValues.bytes(savedGrown.variable("tail"), "tail", 4)
        vSize = SavedValues.uint32(savedGrown.variable("size"), "size")
        vMatches = SavedValues.uint32(savedGrown.variable("matches"), "matches")
        vMisses = SavedValues.uint32(savedGrown.variable("misses"), "misses")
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
        SavedValues.bytes(savedGrown.variable("frame"), "frame", 8)
        SavedValues.bytes(savedGrown.variable("tail"), "tail", 4)
        SavedValues.uint32(savedGrown.variable("size"), "size")
        SavedValues.uint32(savedGrown.variable("matches"), "matches")
        SavedValues.uint32(savedGrown.variable("misses"), "misses")
        SavedValues.uint32(savedGrown.variable("errors"), "errors")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticBytesState = StaticBytesState.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticBytesState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticBytesState, HistoryId>> =
            listOf(StateTarget(StaticBytesState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticBytesState, HistoryId>(
            StaticBytesState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticBytesState, HistoryId>(
            StaticBytesState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticBytesState, HistoryId>(
            StaticBytesState.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticBytesState, HistoryId>(
            StaticBytesState.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 4, as the microstep reads it.
        val transitionIdleAt4 = EnabledTransition<StaticBytesState, HistoryId>(
            StaticBytesState.Idle,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 5, as the microstep reads it.
        val transitionIdleAt5 = EnabledTransition<StaticBytesState, HistoryId>(
            StaticBytesState.Idle,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 6, as the microstep reads it.
        val transitionIdleAt6 = EnabledTransition<StaticBytesState, HistoryId>(
            StaticBytesState.Idle,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 7, as the microstep reads it.
        val transitionIdleAt7 = EnabledTransition<StaticBytesState, HistoryId>(
            StaticBytesState.Idle,
            emptyList(),
            7,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 8, as the microstep reads it.
        val transitionIdleAt8 = EnabledTransition<StaticBytesState, HistoryId>(
            StaticBytesState.Idle,
            emptyList(),
            8,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticBytesState? = when (stateId) {
        "idle" -> StaticBytesState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticBytesState): String = when (state) {
        is StaticBytesState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticBytesState): Int = when (state) {
        is StaticBytesState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticBytesEvent? = when (name) {
        "check" -> StaticBytesEvent.Check
        "copy" -> StaticBytesEvent.Copy
        "error.execution" -> StaticBytesEvent.Error.Execution
        "fill" -> StaticBytesEvent.Fill
        "measure" -> StaticBytesEvent.Measure
        "other" -> StaticBytesEvent.Other
        "reset" -> StaticBytesEvent.Reset
        "toowide" -> StaticBytesEvent.Toowide
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticBytesEvent): String? = when (event) {
        is StaticBytesEvent.Check -> "check"
        is StaticBytesEvent.Copy -> "copy"
        is StaticBytesEvent.Error.Execution -> "error.execution"
        is StaticBytesEvent.Fill -> "fill"
        is StaticBytesEvent.Measure -> "measure"
        is StaticBytesEvent.Other -> "other"
        is StaticBytesEvent.Reset -> "reset"
        is StaticBytesEvent.Toowide -> "toowide"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticBytesState, event: StaticBytesEvent?): EnabledTransition<StaticBytesState, HistoryId>? = when (state) {
        is StaticBytesState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticBytesState, event: StaticBytesEvent?): EnabledTransition<StaticBytesState, HistoryId>? = when {
        event is StaticBytesEvent.Fill -> TransitionsPart0.transitionIdleAt0
        event is StaticBytesEvent.Toowide -> TransitionsPart0.transitionIdleAt1
        event is StaticBytesEvent.Reset -> TransitionsPart0.transitionIdleAt2
        event is StaticBytesEvent.Other -> TransitionsPart0.transitionIdleAt3
        event is StaticBytesEvent.Copy -> TransitionsPart0.transitionIdleAt4
        event is StaticBytesEvent.Check && vFrame.contentEquals("ab".toByteArray()) -> TransitionsPart0.transitionIdleAt5
        event is StaticBytesEvent.Check && !vFrame.contentEquals("ab".toByteArray()) -> TransitionsPart0.transitionIdleAt6
        event is StaticBytesEvent.Measure -> TransitionsPart0.transitionIdleAt7
        event is StaticBytesEvent.Error.Execution -> TransitionsPart0.transitionIdleAt8
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_bytes.scxml:25 :: _machine
    override fun onEntry(state: StaticBytesState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticBytesState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_bytes.scxml:35 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_bytes.scxml:25 :: _machine
    override fun onExit(state: StaticBytesState) {
        when (state) {
            is StaticBytesState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_bytes.scxml:35 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_bytes.scxml:25 :: _machine
    override fun executeTransitionContent(source: StaticBytesState, transitionIndex: Int) {
        when (source) {
            is StaticBytesState.Idle -> transitionContentOfIdle(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: static_bytes.scxml:36 :: idle :: _transition_0

            if (try { vFrame = com.sce.forge.runtime.SceChecked.bounded("abcdefgh".toByteArray(), 8); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='frame'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_bytes.scxml:39 :: idle :: _transition_1

            if (try { vFrame = com.sce.forge.runtime.SceChecked.bounded("abcdefghi".toByteArray(), 8); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='frame'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_bytes.scxml:42 :: idle :: _transition_2

            if (try { vFrame = com.sce.forge.runtime.SceChecked.bounded("ab".toByteArray(), 8); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='frame'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_bytes.scxml:45 :: idle :: _transition_3

            if (try { vFrame = com.sce.forge.runtime.SceChecked.bounded("ba".toByteArray(), 8); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='frame'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt4() {
                // SCE-MAP: static_bytes.scxml:48 :: idle :: _transition_4

            if (try { vTail = com.sce.forge.runtime.SceChecked.bounded(vFrame, 4); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='tail'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt5() {
                // SCE-MAP: static_bytes.scxml:51 :: idle :: _transition_5

            if (try { vMatches = com.sce.forge.runtime.SceChecked.add(vMatches, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='matches'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt6() {
                // SCE-MAP: static_bytes.scxml:54 :: idle :: _transition_6

            if (try { vMisses = com.sce.forge.runtime.SceChecked.add(vMisses, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='misses'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt7() {
                // SCE-MAP: static_bytes.scxml:57 :: idle :: _transition_7

            vSize = vFrame.size.toUInt()
    }

    private fun transitionContentOfIdleAt8() {
                // SCE-MAP: static_bytes.scxml:60 :: idle :: _transition_8

            if (try { vErrors = com.sce.forge.runtime.SceChecked.add(vErrors, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticBytesEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='errors'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
