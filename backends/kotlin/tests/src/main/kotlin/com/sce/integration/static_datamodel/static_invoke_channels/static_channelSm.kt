// SCE-GENERATED — DO NOT EDIT
// source-hash: c85c0c74b1cf084f88bef9aced07214d888cccc204c07b6c5da1ec76ed3b5dd3
// source: static_channel.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_channel.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_channel.scxml:24 :: _machine

package com.sce.integration.static_datamodel.static_invoke_channels

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticChannelState : State {
    data object Lost : StaticChannelState
    data object Recovering : StaticChannelState
    data object Retired : StaticChannelState
    data object Streaming : StaticChannelState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticChannelEvent : Event {
    sealed interface Channel : StaticChannelEvent {
        data object Lost : Channel
        data object Restored : Channel
    }
    sealed interface Error : StaticChannelEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Fault : StaticChannelEvent
    data object Ready : StaticChannelEvent
    data object Recover : StaticChannelEvent
}
// --- State Machine (W3C SCXML) ---

class StaticChannelStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticChannelState, StaticChannelEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `camera` datamodel variable, the machine's own. */
    private var vCamera: UByte = 0.toUByte()
    /** W3C SCXML 5.2: the `faults` datamodel variable, the machine's own. */
    private var vFaults: UByte = 0.toUByte()

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var camera: UByte? = null
        var faults: UByte? = null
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
        vCamera = params.camera ?: (0.toUByte())
        vFaults = params.faults ?: (0.toUByte())
    }

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticChannelState>,
        val truncated: Boolean,
    )

    private val _snapshot = kotlinx.coroutines.flow.MutableStateFlow(
        Snapshot(emptySet(), false)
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
        _snapshot.value = Snapshot(activeConfiguration, truncated)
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
        first = "e8157974655d8fa34758ee908d1aea0935d41b486b6d76b578a64771f06ff877",
        revised = "b74f49689a4e5a52ba2fad067022abc2d4aee83636a5eb836bf8dde7247bf603",
        format2First = "e8157974655d8fa34758ee908d1aea0935d41b486b6d76b578a64771f06ff877",
        format2Revised = "b74f49689a4e5a52ba2fad067022abc2d4aee83636a5eb836bf8dde7247bf603",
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
        variables += "camera" to SavedValues.of(vCamera)
        variables += "faults" to SavedValues.of(vFaults)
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
        vCamera = SavedValues.uint8(savedGrown.variable("camera"), "camera")
        vFaults = SavedValues.uint8(savedGrown.variable("faults"), "faults")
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
        SavedValues.uint8(savedGrown.variable("camera"), "camera")
        SavedValues.uint8(savedGrown.variable("faults"), "faults")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticChannelState = StaticChannelState.Streaming

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = false

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = true

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: StaticChannelState): Boolean = when (state) {
        is StaticChannelState.Retired -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticChannelState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticChannelState, HistoryId>> =
            listOf(StateTarget(StaticChannelState.Streaming))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: lost's transition 0, as the microstep reads it.
        val transitionLostAt0 = EnabledTransition<StaticChannelState, HistoryId>(
            StaticChannelState.Lost,
            listOf(StateTarget(StaticChannelState.Recovering)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: recovering's transition 0, as the microstep reads it.
        val transitionRecoveringAt0 = EnabledTransition<StaticChannelState, HistoryId>(
            StaticChannelState.Recovering,
            listOf(StateTarget(StaticChannelState.Streaming)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: streaming's transition 0, as the microstep reads it.
        val transitionStreamingAt0 = EnabledTransition<StaticChannelState, HistoryId>(
            StaticChannelState.Streaming,
            listOf(StateTarget(StaticChannelState.Retired)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: streaming's transition 1, as the microstep reads it.
        val transitionStreamingAt1 = EnabledTransition<StaticChannelState, HistoryId>(
            StaticChannelState.Streaming,
            listOf(StateTarget(StaticChannelState.Lost)),
            1,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticChannelState? = when (stateId) {
        "lost" -> StaticChannelState.Lost
        "recovering" -> StaticChannelState.Recovering
        "retired" -> StaticChannelState.Retired
        "streaming" -> StaticChannelState.Streaming
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticChannelState): String = when (state) {
        is StaticChannelState.Lost -> "lost"
        is StaticChannelState.Recovering -> "recovering"
        is StaticChannelState.Retired -> "retired"
        is StaticChannelState.Streaming -> "streaming"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticChannelState): Int = when (state) {
        is StaticChannelState.Lost -> 1
        is StaticChannelState.Recovering -> 2
        is StaticChannelState.Retired -> 3
        is StaticChannelState.Streaming -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticChannelEvent? = when (name) {
        "channel.lost" -> StaticChannelEvent.Channel.Lost
        "channel.restored" -> StaticChannelEvent.Channel.Restored
        "error.communication" -> StaticChannelEvent.Error.Communication
        "error.execution" -> StaticChannelEvent.Error.Execution
        "fault" -> StaticChannelEvent.Fault
        "ready" -> StaticChannelEvent.Ready
        "recover" -> StaticChannelEvent.Recover
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticChannelEvent): String? = when (event) {
        is StaticChannelEvent.Channel.Lost -> "channel.lost"
        is StaticChannelEvent.Channel.Restored -> "channel.restored"
        is StaticChannelEvent.Error.Communication -> "error.communication"
        is StaticChannelEvent.Error.Execution -> "error.execution"
        is StaticChannelEvent.Fault -> "fault"
        is StaticChannelEvent.Ready -> "ready"
        is StaticChannelEvent.Recover -> "recover"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticChannelState, event: StaticChannelEvent?): EnabledTransition<StaticChannelState, HistoryId>? = when (state) {
        is StaticChannelState.Lost -> firstEnabledTransitionOfLost(state, event)
        is StaticChannelState.Recovering -> firstEnabledTransitionOfRecovering(state, event)
        is StaticChannelState.Streaming -> firstEnabledTransitionOfStreaming(state, event)
        else -> null
    }


    // lost's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfLost(state: StaticChannelState, event: StaticChannelEvent?): EnabledTransition<StaticChannelState, HistoryId>? = when {
        event is StaticChannelEvent.Recover -> TransitionsPart0.transitionLostAt0
        else -> null
    }


    // recovering's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRecovering(state: StaticChannelState, event: StaticChannelEvent?): EnabledTransition<StaticChannelState, HistoryId>? = when {
        event is StaticChannelEvent.Ready -> TransitionsPart0.transitionRecoveringAt0
        else -> null
    }


    // streaming's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfStreaming(state: StaticChannelState, event: StaticChannelEvent?): EnabledTransition<StaticChannelState, HistoryId>? = when {
        event is StaticChannelEvent.Fault && vFaults == vCamera -> TransitionsPart0.transitionStreamingAt0
        event is StaticChannelEvent.Fault -> TransitionsPart0.transitionStreamingAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_channel.scxml:24 :: _machine
    override fun onEntry(state: StaticChannelState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticChannelState.Lost -> onEntryOfLost()
            is StaticChannelState.Recovering -> onEntryOfRecovering()
            is StaticChannelState.Retired -> onEntryOfRetired()
            is StaticChannelState.Streaming -> onEntryOfStreaming()
        }
    }


    private fun onEntryOfLost() {
                // SCE-MAP: static_channel.scxml:36 :: lost :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "camera", (vCamera).toLong())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(StaticChannelEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_0")
                return@send true
            }
            toParent("channel.lost", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    private fun onEntryOfRecovering() {
                // SCE-MAP: static_channel.scxml:44 :: recovering :: _state_body
    }

    private fun onEntryOfRetired() {
                // SCE-MAP: static_channel.scxml:51 :: retired :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfStreaming() {
                // SCE-MAP: static_channel.scxml:30 :: streaming :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_channel.scxml:24 :: _machine
    override fun onExit(state: StaticChannelState) {
        when (state) {
            is StaticChannelState.Lost -> onExitOfLost()
            is StaticChannelState.Recovering -> onExitOfRecovering()
            is StaticChannelState.Retired -> onExitOfRetired()
            is StaticChannelState.Streaming -> onExitOfStreaming()
        }
    }


    private fun onExitOfLost() {
                // SCE-MAP: static_channel.scxml:36 :: lost :: _state_body
    }

    private fun onExitOfRecovering() {
                // SCE-MAP: static_channel.scxml:44 :: recovering :: _state_body
    }

    private fun onExitOfRetired() {
                // SCE-MAP: static_channel.scxml:51 :: retired :: _state_body
    }

    private fun onExitOfStreaming() {
                // SCE-MAP: static_channel.scxml:30 :: streaming :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_channel.scxml:24 :: _machine
    override fun executeTransitionContent(source: StaticChannelState, transitionIndex: Int) {
        when (source) {
            is StaticChannelState.Recovering -> transitionContentOfRecovering(transitionIndex)
            is StaticChannelState.Streaming -> transitionContentOfStreaming(transitionIndex)
            else -> {}
        }
    }


    // The content of `recovering`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfRecovering(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfRecoveringAt0()
            else -> {}
        }
    }


    private fun transitionContentOfRecoveringAt0() {
                // SCE-MAP: static_channel.scxml:45 :: recovering :: _transition_0


            if (run send@{
            val sendPayload = mutableMapOf<String, Any?>()
            putParam(sendPayload, "camera", (vCamera).toLong())

            val sendData = buildJsonFromParams(sendPayload)
            // W3C SCXML 6.4 (test191): Send event to parent via invoke callback.
            // W3C SCXML C.1: a session its host started, not an `<invoke>`, has
            // no parent — error.communication, nothing delivered, the block ended.
            val toParent = onSendToParent
            if (toParent == null) {
                raisePlatformError(StaticChannelEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send target='#_parent'> has no parent session to reach", "__send_1")
                return@send true
            }
            toParent("channel.restored", sendData)
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    // The content of `streaming`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfStreaming(transitionIndex: Int) {
        when (transitionIndex) {
            1 -> transitionContentOfStreamingAt1()
            else -> {}
        }
    }


    private fun transitionContentOfStreamingAt1() {
                // SCE-MAP: static_channel.scxml:32 :: streaming :: _transition_1

            if (try { vFaults = com.sce.forge.runtime.SceChecked.add(vFaults, 1.toUByte()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticChannelEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='faults'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
