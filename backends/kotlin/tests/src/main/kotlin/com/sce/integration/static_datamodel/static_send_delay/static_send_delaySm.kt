// SCE-GENERATED — DO NOT EDIT
// source-hash: 4db84c21297b46de12134931489a21968711415a3ed37c33d320857fd9c46a9e
// source: static_send_delay.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_send_delay.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_send_delay.scxml:14 :: _machine

package com.sce.integration.static_datamodel.static_send_delay

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticSendDelayState : State {
    data object Idle : StaticSendDelayState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticSendDelayEvent : Event {
    data object Arm : StaticSendDelayEvent
    data object Beat : StaticSendDelayEvent
    sealed interface Error : StaticSendDelayEvent {
        data object Execution : Error
    }
    data object Huge : StaticSendDelayEvent
    data object Slow : StaticSendDelayEvent
    data object Soon : StaticSendDelayEvent
}
// --- State Machine (W3C SCXML) ---

class StaticSendDelayStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticSendDelayState, StaticSendDelayEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `wait` datamodel variable, published (`sce:direction="out"`). */
    private var vWait: UInt = 100.toUInt()

    /** What the published `wait` holds. */
    val wait: UInt get() = vWait
    /** W3C SCXML 5.2: the `beats` datamodel variable, published (`sce:direction="out"`). */
    private var vBeats: UInt = 0.toUInt()

    /** What the published `beats` holds. */
    val beats: UInt get() = vBeats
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
        var wait: UInt? = null
        var beats: UInt? = null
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
        vWait = params.wait ?: (100.toUInt())
        vBeats = params.beats ?: (0.toUInt())
        vRefusals = params.refusals ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val wait: UInt,
        val beats: UInt,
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
        val configuration: Set<StaticSendDelayState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        wait = vWait,
        beats = vBeats,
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
        first = "33de80ca2278bece82d234d06b1ff17a944a2b9ecc07ab8fc5ffd37a81a7fa93",
        revised = "0f1c5653ad66d39e7577e79f285e18c08b7143f72e60ca9e774beafbb9602739",
        format2First = "33de80ca2278bece82d234d06b1ff17a944a2b9ecc07ab8fc5ffd37a81a7fa93",
        format2Revised = "0f1c5653ad66d39e7577e79f285e18c08b7143f72e60ca9e774beafbb9602739",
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
        variables += "wait" to SavedValues.of(vWait)
        variables += "beats" to SavedValues.of(vBeats)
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
        vWait = SavedValues.uint32(savedGrown.variable("wait"), "wait")
        vBeats = SavedValues.uint32(savedGrown.variable("beats"), "beats")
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
        SavedValues.uint32(savedGrown.variable("wait"), "wait")
        SavedValues.uint32(savedGrown.variable("beats"), "beats")
        SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticSendDelayState = StaticSendDelayState.Idle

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

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticSendDelayState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticSendDelayState, HistoryId>> =
            listOf(StateTarget(StaticSendDelayState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticSendDelayState, HistoryId>(
            StaticSendDelayState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticSendDelayState, HistoryId>(
            StaticSendDelayState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticSendDelayState, HistoryId>(
            StaticSendDelayState.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticSendDelayState, HistoryId>(
            StaticSendDelayState.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 4, as the microstep reads it.
        val transitionIdleAt4 = EnabledTransition<StaticSendDelayState, HistoryId>(
            StaticSendDelayState.Idle,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 5, as the microstep reads it.
        val transitionIdleAt5 = EnabledTransition<StaticSendDelayState, HistoryId>(
            StaticSendDelayState.Idle,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticSendDelayState? = when (stateId) {
        "idle" -> StaticSendDelayState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticSendDelayState): String = when (state) {
        is StaticSendDelayState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticSendDelayState): Int = when (state) {
        is StaticSendDelayState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticSendDelayEvent? = when (name) {
        "arm" -> StaticSendDelayEvent.Arm
        "beat" -> StaticSendDelayEvent.Beat
        "error.execution" -> StaticSendDelayEvent.Error.Execution
        "huge" -> StaticSendDelayEvent.Huge
        "slow" -> StaticSendDelayEvent.Slow
        "soon" -> StaticSendDelayEvent.Soon
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticSendDelayEvent): String? = when (event) {
        is StaticSendDelayEvent.Arm -> "arm"
        is StaticSendDelayEvent.Beat -> "beat"
        is StaticSendDelayEvent.Error.Execution -> "error.execution"
        is StaticSendDelayEvent.Huge -> "huge"
        is StaticSendDelayEvent.Slow -> "slow"
        is StaticSendDelayEvent.Soon -> "soon"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticSendDelayState, event: StaticSendDelayEvent?): EnabledTransition<StaticSendDelayState, HistoryId>? = when (state) {
        is StaticSendDelayState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticSendDelayState, event: StaticSendDelayEvent?): EnabledTransition<StaticSendDelayState, HistoryId>? = when {
        event is StaticSendDelayEvent.Arm -> TransitionsPart0.transitionIdleAt0
        event is StaticSendDelayEvent.Slow -> TransitionsPart0.transitionIdleAt1
        event is StaticSendDelayEvent.Soon -> TransitionsPart0.transitionIdleAt2
        event is StaticSendDelayEvent.Huge -> TransitionsPart0.transitionIdleAt3
        event is StaticSendDelayEvent.Beat -> TransitionsPart0.transitionIdleAt4
        event is StaticSendDelayEvent.Error.Execution -> TransitionsPart0.transitionIdleAt5
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_send_delay.scxml:14 :: _machine
    override fun onEntry(state: StaticSendDelayState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticSendDelayState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_send_delay.scxml:21 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_send_delay.scxml:14 :: _machine
    override fun onExit(state: StaticSendDelayState) {
        when (state) {
            is StaticSendDelayState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_send_delay.scxml:21 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_send_delay.scxml:14 :: _machine
    override fun executeTransitionContent(source: StaticSendDelayState, transitionIndex: Int) {
        when (source) {
            is StaticSendDelayState.Idle -> transitionContentOfIdle(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: static_send_delay.scxml:22 :: idle :: _transition_0


            if (run send@{
            // The delay is a string computed from the machine's fields now, and
            // read as the CSS2 time it must be (ARCHITECTURE.md, "Durations"):
            // an operation that fails, or a value that is no time, is the
            // argument error, and the message is not scheduled under some
            // default wait.
            val sendDelayText: String = vWait.toString() + "ms"
            val sendDelayUs = com.sce.runtime.SendHelper.parseDelayUs(sendDelayText) ?: run {
                raisePlatformError(StaticSendDelayEvent.Error.Execution, ErrorReason.SEND_DELAY_INVALID, "<send> delayexpr is not a CSS2 time", "__send_0")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_0", com.sce.runtime.SendHelper.delayTicksMs(sendDelayUs), StaticSendDelayEvent.Beat, EventMetadata.sentBy(sessionId, sendId = "__send_0", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_send_delay.scxml:25 :: idle :: _transition_1

            if (try { vWait = com.sce.forge.runtime.SceChecked.mul(vWait, 2.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendDelayEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='wait'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_send_delay.scxml:28 :: idle :: _transition_2


            if (run send@{
            // The delay is a string computed from the machine's fields now, and
            // read as the CSS2 time it must be (ARCHITECTURE.md, "Durations"):
            // an operation that fails, or a value that is no time, is the
            // argument error, and the message is not scheduled under some
            // default wait.
            val sendDelayText: String = "soon"
            val sendDelayUs = com.sce.runtime.SendHelper.parseDelayUs(sendDelayText) ?: run {
                raisePlatformError(StaticSendDelayEvent.Error.Execution, ErrorReason.SEND_DELAY_INVALID, "<send> delayexpr is not a CSS2 time", "__send_1")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_1", com.sce.runtime.SendHelper.delayTicksMs(sendDelayUs), StaticSendDelayEvent.Beat, EventMetadata.sentBy(sessionId, sendId = "__send_1", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_send_delay.scxml:31 :: idle :: _transition_3


            if (run send@{
            // The delay is a string computed from the machine's fields now, and
            // read as the CSS2 time it must be (ARCHITECTURE.md, "Durations"):
            // an operation that fails, or a value that is no time, is the
            // argument error, and the message is not scheduled under some
            // default wait.
            val sendDelayText: String = try {
                com.sce.forge.runtime.SceChecked.mul(vWait, 100000000.toUInt()).toString() + "ms"
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                raisePlatformError(StaticSendDelayEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> delayexpr could not be evaluated", "__send_2")
                return@send true
            }
            val sendDelayUs = com.sce.runtime.SendHelper.parseDelayUs(sendDelayText) ?: run {
                raisePlatformError(StaticSendDelayEvent.Error.Execution, ErrorReason.SEND_DELAY_INVALID, "<send> delayexpr is not a CSS2 time", "__send_2")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("__send_2", com.sce.runtime.SendHelper.delayTicksMs(sendDelayUs), StaticSendDelayEvent.Beat, EventMetadata.sentBy(sessionId, sendId = "__send_2", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt4() {
                // SCE-MAP: static_send_delay.scxml:34 :: idle :: _transition_4

            if (try { vBeats = com.sce.forge.runtime.SceChecked.add(vBeats, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendDelayEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='beats'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt5() {
                // SCE-MAP: static_send_delay.scxml:37 :: idle :: _transition_5

            if (try { vRefusals = com.sce.forge.runtime.SceChecked.add(vRefusals, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendDelayEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='refusals'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
