// SCE-GENERATED — DO NOT EDIT
// source-hash: d2bf7c2bf48d21fa3f898f558662bde21496a56c3940cb40458968b5a302c92b
// source: static_send_target.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_send_target.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_send_target.scxml:18 :: _machine

package com.sce.integration.static_datamodel.static_send_target

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticSendTargetState : State {
    data object Idle : StaticSendTargetState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticSendTargetEvent : Event {
    sealed interface Aim : StaticSendTargetEvent {
        data object Internal : Aim
        data object Parent : Aim
        data object Stranger : Aim
    }
    sealed interface Error : StaticSendTargetEvent {
        data object Communication : Error
        data object Execution : Error
    }
    data object Fire : StaticSendTargetEvent
    data object Landed : StaticSendTargetEvent
    data object Narrow : StaticSendTargetEvent
}
// --- State Machine (W3C SCXML) ---

class StaticSendTargetStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticSendTargetState, StaticSendTargetEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `route` datamodel variable, the machine's own. */
    private var vRoute: String = "#_internal"
    /** W3C SCXML 5.2: the `landed` datamodel variable, published (`sce:direction="out"`). */
    private var vLanded: UInt = 0.toUInt()

    /** What the published `landed` holds. */
    val landed: UInt get() = vLanded
    /** W3C SCXML 5.2: the `refused` datamodel variable, published (`sce:direction="out"`). */
    private var vRefused: UInt = 0.toUInt()

    /** What the published `refused` holds. */
    val refused: UInt get() = vRefused

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var route: String? = null
        var landed: UInt? = null
        var refused: UInt? = null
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
        vRoute = params.route ?: ("#_internal")
        vLanded = params.landed ?: (0.toUInt())
        vRefused = params.refused ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val landed: UInt,
        val refused: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticSendTargetState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        landed = vLanded,
        refused = vRefused,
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
        first = "bc863388d4492ecbc92204f377e9e4bb03c09312cb692c262c1b41146eab182d",
        revised = "60bbf82df8219cee9dfc10640d609b39d8f38d3101bb4758e6d5e5665cb9236e",
        format2First = "bc863388d4492ecbc92204f377e9e4bb03c09312cb692c262c1b41146eab182d",
        format2Revised = "60bbf82df8219cee9dfc10640d609b39d8f38d3101bb4758e6d5e5665cb9236e",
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
        variables += "route" to SavedValues.of(vRoute)
        variables += "landed" to SavedValues.of(vLanded)
        variables += "refused" to SavedValues.of(vRefused)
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
        vRoute = SavedValues.string(savedGrown.variable("route"), "route", 24)
        vLanded = SavedValues.uint32(savedGrown.variable("landed"), "landed")
        vRefused = SavedValues.uint32(savedGrown.variable("refused"), "refused")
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
        SavedValues.string(savedGrown.variable("route"), "route", 24)
        SavedValues.uint32(savedGrown.variable("landed"), "landed")
        SavedValues.uint32(savedGrown.variable("refused"), "refused")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticSendTargetState = StaticSendTargetState.Idle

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
    override val documentInitialTargets: List<EntryTarget<StaticSendTargetState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticSendTargetState, HistoryId>> =
            listOf(StateTarget(StaticSendTargetState.Idle))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticSendTargetState, HistoryId>(
            StaticSendTargetState.Idle,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 1, as the microstep reads it.
        val transitionIdleAt1 = EnabledTransition<StaticSendTargetState, HistoryId>(
            StaticSendTargetState.Idle,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 2, as the microstep reads it.
        val transitionIdleAt2 = EnabledTransition<StaticSendTargetState, HistoryId>(
            StaticSendTargetState.Idle,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 3, as the microstep reads it.
        val transitionIdleAt3 = EnabledTransition<StaticSendTargetState, HistoryId>(
            StaticSendTargetState.Idle,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 4, as the microstep reads it.
        val transitionIdleAt4 = EnabledTransition<StaticSendTargetState, HistoryId>(
            StaticSendTargetState.Idle,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 5, as the microstep reads it.
        val transitionIdleAt5 = EnabledTransition<StaticSendTargetState, HistoryId>(
            StaticSendTargetState.Idle,
            emptyList(),
            5,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: idle's transition 6, as the microstep reads it.
        val transitionIdleAt6 = EnabledTransition<StaticSendTargetState, HistoryId>(
            StaticSendTargetState.Idle,
            emptyList(),
            6,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticSendTargetState? = when (stateId) {
        "idle" -> StaticSendTargetState.Idle
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticSendTargetState): String = when (state) {
        is StaticSendTargetState.Idle -> "idle"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticSendTargetState): Int = when (state) {
        is StaticSendTargetState.Idle -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticSendTargetEvent? = when (name) {
        "aim.internal" -> StaticSendTargetEvent.Aim.Internal
        "aim.parent" -> StaticSendTargetEvent.Aim.Parent
        "aim.stranger" -> StaticSendTargetEvent.Aim.Stranger
        "error.communication" -> StaticSendTargetEvent.Error.Communication
        "error.execution" -> StaticSendTargetEvent.Error.Execution
        "fire" -> StaticSendTargetEvent.Fire
        "landed" -> StaticSendTargetEvent.Landed
        "narrow" -> StaticSendTargetEvent.Narrow
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticSendTargetEvent): String? = when (event) {
        is StaticSendTargetEvent.Aim.Internal -> "aim.internal"
        is StaticSendTargetEvent.Aim.Parent -> "aim.parent"
        is StaticSendTargetEvent.Aim.Stranger -> "aim.stranger"
        is StaticSendTargetEvent.Error.Communication -> "error.communication"
        is StaticSendTargetEvent.Error.Execution -> "error.execution"
        is StaticSendTargetEvent.Fire -> "fire"
        is StaticSendTargetEvent.Landed -> "landed"
        is StaticSendTargetEvent.Narrow -> "narrow"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticSendTargetState, event: StaticSendTargetEvent?): EnabledTransition<StaticSendTargetState, HistoryId>? = when (state) {
        is StaticSendTargetState.Idle -> firstEnabledTransitionOfIdle(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticSendTargetState, event: StaticSendTargetEvent?): EnabledTransition<StaticSendTargetState, HistoryId>? = when {
        event is StaticSendTargetEvent.Fire -> TransitionsPart0.transitionIdleAt0
        event is StaticSendTargetEvent.Narrow -> TransitionsPart0.transitionIdleAt1
        event is StaticSendTargetEvent.Aim.Internal -> TransitionsPart0.transitionIdleAt2
        event is StaticSendTargetEvent.Aim.Parent -> TransitionsPart0.transitionIdleAt3
        event is StaticSendTargetEvent.Aim.Stranger -> TransitionsPart0.transitionIdleAt4
        event is StaticSendTargetEvent.Landed -> TransitionsPart0.transitionIdleAt5
        event is StaticSendTargetEvent.Error.Communication -> TransitionsPart0.transitionIdleAt6
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_send_target.scxml:18 :: _machine
    override fun onEntry(state: StaticSendTargetState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticSendTargetState.Idle -> onEntryOfIdle()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_send_target.scxml:25 :: idle :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_send_target.scxml:18 :: _machine
    override fun onExit(state: StaticSendTargetState) {
        when (state) {
            is StaticSendTargetState.Idle -> onExitOfIdle()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_send_target.scxml:25 :: idle :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_send_target.scxml:18 :: _machine
    override fun executeTransitionContent(source: StaticSendTargetState, transitionIndex: Int) {
        when (source) {
            is StaticSendTargetState.Idle -> transitionContentOfIdle(transitionIndex)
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
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: static_send_target.scxml:26 :: idle :: _transition_0


            if (run send@{
            // docs/adr/0005, decision 3: the target is a string computed from the
            // machine's fields now, and the send goes only by a route the document
            // declared as `sce:targets`. A value in none of them names no route this
            // send may take — an address nobody answers at, which is reported below as
            // error.communication (W3C SCXML C.1) — and an operation that fails cannot
            // be evaluated, the argument error.
            val _computed: String = vRoute
            val _rt: String = if (_computed == "#_internal" || _computed == "#_parent") _computed else ""
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(StaticSendTargetEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, or to a route the send does not declare, so there is no target to reach", "__send_0")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
_rt,
StaticSendTargetEvent.Landed,
"landed",
                sendData,
0L,
                "__send_0",
                StaticSendTargetEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(StaticSendTargetEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_0")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(StaticSendTargetEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_0")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt1() {
                // SCE-MAP: static_send_target.scxml:29 :: idle :: _transition_1


            if (run send@{
            // docs/adr/0005, decision 3: the target is a string computed from the
            // machine's fields now, and the send goes only by a route the document
            // declared as `sce:targets`. A value in none of them names no route this
            // send may take — an address nobody answers at, which is reported below as
            // error.communication (W3C SCXML C.1) — and an operation that fails cannot
            // be evaluated, the argument error.
            val _computed: String = vRoute
            val _rt: String = if (_computed == "#_parent") _computed else ""
            if (com.sce.runtime.SendHelper.isUnreachableTarget(_rt)) {
                // W3C SCXML C.1 (test496): a target that names nothing is not
                // reachable — error.communication, nothing delivered, and the
                // error ends the block as any other would (W3C SCXML 4.9).
                raisePlatformError(StaticSendTargetEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr evaluated to nothing, or to a route the send does not declare, so there is no target to reach", "__send_1")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 6.2.4 + C.1: a targetexpr is a target — the value is
            // routed as the same value written in `target` is, at once or after
            // the delay, by the table SendHelper.classifyTarget holds (C++
            // `SendHelper::classifyTarget`). A written target that names a
            // session by its id (`#_scxml_<id>`, the bare prefix naming this
            // session, test 190, or a published location) is routed by it too,
            // so it reaches what the same value computed reaches: this session,
            // the parent or a running child (docs/adr/0214, the amendment of
            // 2026-12-09); anything else is error.communication.
            when (sendToTarget(
_rt,
StaticSendTargetEvent.Landed,
"landed",
                sendData,
0L,
                "__send_1",
                StaticSendTargetEvent.Error.Communication,
            )) {
                com.sce.runtime.TargetSendOutcome.UNSUPPORTED -> {
                    raisePlatformError(StaticSendTargetEvent.Error.Execution, ErrorReason.SEND_TARGET_INVALID, "<send> targetexpr produced a value that is not a target", "__send_1")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.UNREACHABLE -> {
                    raisePlatformError(StaticSendTargetEvent.Error.Communication, ErrorReason.TARGET_UNREACHABLE, "<send> targetexpr names a session this processor cannot reach", "__send_1")
                    return@send true
                }
                com.sce.runtime.TargetSendOutcome.SENT -> {}
            }
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfIdleAt2() {
                // SCE-MAP: static_send_target.scxml:32 :: idle :: _transition_2

            vRoute = "#_internal"
    }

    private fun transitionContentOfIdleAt3() {
                // SCE-MAP: static_send_target.scxml:35 :: idle :: _transition_3

            vRoute = "#_parent"
    }

    private fun transitionContentOfIdleAt4() {
                // SCE-MAP: static_send_target.scxml:38 :: idle :: _transition_4

            vRoute = "#_scxml_stranger"
    }

    private fun transitionContentOfIdleAt5() {
                // SCE-MAP: static_send_target.scxml:41 :: idle :: _transition_5

            if (try { vLanded = com.sce.forge.runtime.SceChecked.add(vLanded, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendTargetEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='landed'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfIdleAt6() {
                // SCE-MAP: static_send_target.scxml:44 :: idle :: _transition_6

            if (try { vRefused = com.sce.forge.runtime.SceChecked.add(vRefused, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticSendTargetEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='refused'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
