// SCE-GENERATED — DO NOT EDIT
// source-hash: 9a655cf479fcb244b1dbab6d12bf0d1a6d5bdf2bddc253982638ed863549ec54
// source: static_send_http.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_send_http.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_send_http.scxml:35 :: _machine

package com.sce.integration.static_datamodel.static_send_http

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticSendHttpState : State {
    data object Idle : StaticSendHttpState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticSendHttpEvent : Event {
    data object Boom : StaticSendHttpEvent
    data object Bump : StaticSendHttpEvent
    sealed interface Error : StaticSendHttpEvent {
        data object Execution : Error
    }
    data object Go : StaticSendHttpEvent
    data object Note : StaticSendHttpEvent
}
// --- State Machine (W3C SCXML) ---

class StaticSendHttpStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticSendHttpState, StaticSendHttpEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `count` datamodel variable, the machine's own. */
    private var vCount: UInt = 3.toUInt()
    /** W3C SCXML 5.2: the `ready` datamodel variable, the machine's own. */
    private var vReady: Boolean = false
    /** W3C SCXML 5.2: the `label` datamodel variable, the machine's own. */
    private var vLabel: String = "idle"
    /** W3C SCXML 5.2: the `delta` datamodel variable, the machine's own. */
    private var vDelta: Short = -5
    /** W3C SCXML 5.2: the `ratio` datamodel variable, the machine's own. */
    private var vRatio: Double = 1.5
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
        var count: UInt? = null
        var ready: Boolean? = null
        var label: String? = null
        var delta: Short? = null
        var ratio: Double? = null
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
        vCount = params.count ?: (3.toUInt())
        vReady = params.ready ?: (false)
        vLabel = params.label ?: ("idle")
        vDelta = params.delta ?: (-5)
        vRatio = params.ratio ?: (1.5)
        vErrors = params.errors ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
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
        val configuration: Set<StaticSendHttpState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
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
        first = "00fa415a572dac70afc92855a696126c6cba10c087c24cf7bb2a7d49fa3af55e",
        revised = "d427bc0c830426e6e58b59700bf6df2e93a80bd1c187d436535a9a141233963f",
        format2First = "00fa415a572dac70afc92855a696126c6cba10c087c24cf7bb2a7d49fa3af55e",
        format2Revised = "d427bc0c830426e6e58b59700bf6df2e93a80bd1c187d436535a9a141233963f",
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
        variables += "ready" to SavedValues.of(vReady)
        variables += "label" to SavedValues.of(vLabel)
        variables += "delta" to SavedValues.of(vDelta)
        variables += "ratio" to SavedValues.of(vRatio)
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
        vCount = SavedValues.uint32(savedGrown.variable("count"), "count")
        vReady = SavedValues.bool(savedGrown.variable("ready"), "ready")
        vLabel = SavedValues.string(savedGrown.variable("label"), "label", 16)
        vDelta = SavedValues.int16(savedGrown.variable("delta"), "delta")
        vRatio = SavedValues.float64(savedGrown.variable("ratio"), "ratio")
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
        SavedValues.uint32(savedGrown.variable("count"), "count")
        SavedValues.bool(savedGrown.variable("ready"), "ready")
        SavedValues.string(savedGrown.variable("label"), "label", 16)
        SavedValues.int16(savedGrown.variable("delta"), "delta")
        SavedValues.float64(savedGrown.variable("ratio"), "ratio")
        SavedValues.uint32(savedGrown.variable("errors"), "errors")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticSendHttpState = StaticSendHttpState.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticSendHttpState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticSendHttpState, HistoryId>> =
            listOf(StateTarget(StaticSendHttpState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticSendHttpState, HistoryId>(
            StaticSendHttpState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticSendHttpState, HistoryId>(
            StaticSendHttpState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticSendHttpState, HistoryId>(
            StaticSendHttpState.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticSendHttpState, HistoryId>(
            StaticSendHttpState.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticSendHttpState? = when (stateId) {
        "idle" -> StaticSendHttpState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticSendHttpState): String = when (state) {
        is StaticSendHttpState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticSendHttpState): Int = when (state) {
        is StaticSendHttpState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticSendHttpEvent? = when (name) {
        "boom" -> StaticSendHttpEvent.Boom
        "bump" -> StaticSendHttpEvent.Bump
        "error.execution" -> StaticSendHttpEvent.Error.Execution
        "go" -> StaticSendHttpEvent.Go
        "note" -> StaticSendHttpEvent.Note
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticSendHttpEvent): String? = when (event) {
        is StaticSendHttpEvent.Boom -> "boom"
        is StaticSendHttpEvent.Bump -> "bump"
        is StaticSendHttpEvent.Error.Execution -> "error.execution"
        is StaticSendHttpEvent.Go -> "go"
        is StaticSendHttpEvent.Note -> "note"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticSendHttpState, event: StaticSendHttpEvent?): EnabledTransition<StaticSendHttpState, HistoryId>? = when (state) {
        is StaticSendHttpState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticSendHttpState, event: StaticSendHttpEvent?): EnabledTransition<StaticSendHttpState, HistoryId>? = when {
        event is StaticSendHttpEvent.Bump -> TransitionsPart0.transitionIdleAt0
        event is StaticSendHttpEvent.Go -> TransitionsPart0.transitionIdleAt1
        event is StaticSendHttpEvent.Boom -> TransitionsPart0.transitionIdleAt2
        event is StaticSendHttpEvent.Error.Execution -> TransitionsPart0.transitionIdleAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_send_http.scxml:35 :: _machine
    override fun onEntry(state: StaticSendHttpState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticSendHttpState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_send_http.scxml:45 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_send_http.scxml:35 :: _machine
    override fun onExit(state: StaticSendHttpState) {
        when (state) {
            is StaticSendHttpState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_send_http.scxml:45 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_send_http.scxml:35 :: _machine
    override fun executeTransitionContent(source: StaticSendHttpState, transitionIndex: Int) {
        when (source) {
            is StaticSendHttpState.Idle -> transitionContentOfIdle(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: static_send_http.scxml:46 :: idle :: _transition_0

            vCount = 4.toUInt()

            vReady = true

            vLabel = "busy"
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_send_http.scxml:51 :: idle :: _transition_1


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "count", (vCount).toLong())

            putParam(sendPayload, "ready", vReady)

            putParam(sendPayload, "label", vLabel)

            try {
                putParam(sendPayload, "twice", (com.sce.forge.runtime.SceChecked.mul(vCount, 2.toUInt())).toLong())
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                // docs/adr/0167, D1: a value that cannot be computed refuses the event
                // whole: one error, nothing delivered, and the error ends the block
                // (W3C SCXML 6.2, 4.9).
                raisePlatformError(StaticSendHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> <param name='twice'> could not be computed, so the event is not sent", "__send_0")
                return@send true
            }

            putParam(sendPayload, "delta", (vDelta).toLong())

            putParam(sendPayload, "ratio", vRatio)

            val sendData = buildJsonFromParams(sendPayload)
            // The same pairs as the text a form carries (W3C SCXML C.2), so no
            // `<param>` is evaluated twice.
            val sendWireParams = sendPayload.mapValues { (_, v) ->
                if (v is RepeatedParam) v.values.map { valueToWireString(it) } else listOf(valueToWireString(v))
            }
            // W3C SCXML C.2: BasicHTTP send — one arm for a static and a dynamic target
            val httpContent = ""
            performHttpSend("http://example.invalid/hook", "note", httpContent, sendWireParams, "__send_0")
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_send_http.scxml:61 :: idle :: _transition_2


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "count", (vCount).toLong())

            try {
                putParam(sendPayload, "big", (com.sce.forge.runtime.SceChecked.mul(vCount, 2000000000.toUInt())).toLong())
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                // docs/adr/0167, D1: a value that cannot be computed refuses the event
                // whole: one error, nothing delivered, and the error ends the block
                // (W3C SCXML 6.2, 4.9).
                raisePlatformError(StaticSendHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> <param name='big'> could not be computed, so the event is not sent", "__send_1")
                return@send true
            }

            val sendData = buildJsonFromParams(sendPayload)
            // The same pairs as the text a form carries (W3C SCXML C.2), so no
            // `<param>` is evaluated twice.
            val sendWireParams = sendPayload.mapValues { (_, v) ->
                if (v is RepeatedParam) v.values.map { valueToWireString(it) } else listOf(valueToWireString(v))
            }
            // W3C SCXML C.2: BasicHTTP send — one arm for a static and a dynamic target
            val httpContent = ""
            performHttpSend("http://example.invalid/hook", "note", httpContent, sendWireParams, "__send_1")
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_send_http.scxml:67 :: idle :: _transition_3

            if (try { vErrors = com.sce.forge.runtime.SceChecked.add(vErrors, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendHttpEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='errors'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
