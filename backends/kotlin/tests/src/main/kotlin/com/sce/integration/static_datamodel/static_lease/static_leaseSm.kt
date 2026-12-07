// SCE-GENERATED — DO NOT EDIT
// source-hash: 8369fe618cd323ea1a0fc3fcce00d2bd5e8acc24e2a9b09c20721e6e9990f9bc
// source: static_lease.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_lease.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_lease.scxml:26 :: _machine

package com.sce.integration.static_datamodel.static_lease

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticLeaseState : State {
    data object Closed : StaticLeaseState
    data object Open : StaticLeaseState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticLeaseEvent : Event {
    sealed interface Error : StaticLeaseEvent {
        data object Execution : Error
    }
    sealed interface Lease : StaticLeaseEvent {
        data object Check : Lease
    }
    data object Probe : StaticLeaseEvent
}
// --- State Machine (W3C SCXML) ---

// ── W3C SCXML G.7: `<sce:action>` host dispatch ───────────────────────
/**
 * W3C SCXML G.7: host operations dispatched by `<sce:action>`.
 * The host supplies the side effects while the statechart keeps each
 * operation symbolic. No runtime script engine is involved.
 */
interface StaticLeaseActions {
    fun hear()
    /** The input `heard_ms` as the host holds it now (docs/adr/0172, D2). */
    fun heardMs(): ULong
}

/**
 * [StaticLeaseActions] that performs nothing and records every call in order —
 * the host a test drives the machine with. Read [calls] after the machine
 * has run; each call is compared by value.
 */
class RecordingStaticLeaseActions : StaticLeaseActions {
    /** One recorded host call. */
    sealed interface Call {
        data object Hear : Call
    }

    private val recorded = mutableListOf<Call>()

    /** Every call so far, oldest first. */
    val calls: List<Call>
        get() = recorded.toList()

    /** Forget the calls recorded so far. */
    fun clear() {
        recorded.clear()
    }

    private var inputHeardMs: ULong? = null

    /** The value the machine reads as the input `heard_ms` from the next turn on. */
    fun setHeardMs(value: ULong) {
        inputHeardMs = value
    }

    override fun hear() {
        recorded += Call.Hear
    }
    override fun heardMs(): ULong =
        checkNotNull(inputHeardMs) {
            "RecordingStaticLeaseActions was given no value of the input `heard_ms` (setHeardMs) before a turn that reads it"
        }
}


/**
 * The host a machine whose trace port is on calls in place of its own
 * (docs/adr/0156, D17): each act is told to the step that makes it, by its
 * name with its arguments in the saved form, and handed on to the host; a
 * child's host and an input, which are no acts, are handed on untold.
 */
private class TracedStaticLeaseActions(
    val sceHost: StaticLeaseActions,
    private val sceTell: (String, String?) -> Unit,
) : StaticLeaseActions {

    override fun hear() {
        sceTell("hear", null)
        sceHost.hear()
    }

    override fun heardMs(): ULong = sceHost.heardMs()

    companion object {
        /**
         * The host a machine calls from now on: one that tells [tell] each act
         * and hands it on to [actions], or, for [tell] `null`, the host
         * [actions] stands in for (docs/adr/0156, D17).
         */
        fun told(actions: StaticLeaseActions, tell: ((String, String?) -> Unit)?): StaticLeaseActions {
            val host = if (actions is TracedStaticLeaseActions) actions.sceHost else actions
            return if (tell == null) host else TracedStaticLeaseActions(host, tell)
        }
    }
}

class StaticLeaseStateMachine(
    /**
     * W3C SCXML G.7: the host implementation every `<sce:action>` in this
     * document calls directly (`actions.<op>(…)`) instead of the script
     * engine.
     *
     * A constructor parameter rather than a setter, because the initial
     * state's `<onentry>` can already perform an act — a host installed
     * afterwards would arrive one act too late. It leads the parameter list
     * so it stays in the same position whether or not this machine also
     * takes a script engine.
     */
    actions: StaticLeaseActions,
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticLeaseState, StaticLeaseEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    /**
     * The host every act is handed to: the one this machine was built with, or,
     * while a trace port is set, one that tells each act to the step that makes
     * it and hands it on (docs/adr/0156, D17).
     */
    private var actions: StaticLeaseActions = actions

    override fun tellTraceCalls(tell: ((String, String?) -> Unit)?) {
        actions = TracedStaticLeaseActions.told(actions, tell)
    }

    /**
     * docs/adr/0172, D3: the clock reading the current turn opened at, which
     * `_x.now_ms` reads, given by the engine as it opens the turn ([openTurn]).
     */
    private var sceNowMs: ULong = 0uL

    /**
     * docs/adr/0172, D2: each input as the host held it when the current turn
     * opened, read by every guard and expression of the turn; a ranged input is
     * held as its number. No value before the first turn, which nothing reads.
     */
    private class SceInputs {
        var vHeardMs: ULong = 0uL
    }

    private val sceInputs = SceInputs()

    /**
     * docs/adr/0172, D2 and D3: the turn's sample, taken once as the engine opens
     * the turn, from the clock reading every deadline of the turn is judged
     * against: the instant, and each input as the host holds it now; an input that
     * declares a range is answered in a type of its own, and the sample holds its
     * number (D1a).
     */
    override fun openTurn(nowMs: Long) {
        sceNowMs = nowMs.toULong()
        sceInputs.vHeardMs = actions.heardMs()
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `lease_ms` datamodel variable, published (`sce:direction="out"`). */
    private var vLeaseMs: ULong = 100.toULong()

    /** What the published `lease_ms` holds. */
    val leaseMs: ULong get() = vLeaseMs
    /** W3C SCXML 5.2: the `rearmed` datamodel variable, published (`sce:direction="out"`). */
    private var vRearmed: UInt = 0.toUInt()

    /** What the published `rearmed` holds. */
    val rearmed: UInt get() = vRearmed
    /** W3C SCXML 5.2: the `expired_at` datamodel variable, published (`sce:direction="out"`). */
    private var vExpiredAt: ULong = 0.toULong()

    /** What the published `expired_at` holds. */
    val expiredAt: ULong get() = vExpiredAt
    /** W3C SCXML 5.2: the `before` datamodel variable, published (`sce:direction="out"`). */
    private var vBefore: ULong = 0.toULong()

    /** What the published `before` holds. */
    val before: ULong get() = vBefore
    /** W3C SCXML 5.2: the `after` datamodel variable, published (`sce:direction="out"`). */
    private var vAfter: ULong = 0.toULong()

    /** What the published `after` holds. */
    val after: ULong get() = vAfter

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var leaseMs: ULong? = null
        var rearmed: UInt? = null
        var expiredAt: ULong? = null
        var before: ULong? = null
        var after: ULong? = null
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
        vLeaseMs = params.leaseMs ?: (100.toULong())
        vRearmed = params.rearmed ?: (0.toUInt())
        vExpiredAt = params.expiredAt ?: (0.toULong())
        vBefore = params.before ?: (0.toULong())
        vAfter = params.after ?: (0.toULong())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val leaseMs: ULong,
        val rearmed: UInt,
        val expiredAt: ULong,
        val before: ULong,
        val after: ULong,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticLeaseState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        leaseMs = vLeaseMs,
        rearmed = vRearmed,
        expiredAt = vExpiredAt,
        before = vBefore,
        after = vAfter,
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
        first = "57679e94b529add70d085ea6df0ebf0672509eb4c72d2448e5e3b2ccb0b85356",
        revised = "abfb583357749c91b3c14e637818c7bf20ba6df125569a160400616142d6ce5f",
        format2First = "57679e94b529add70d085ea6df0ebf0672509eb4c72d2448e5e3b2ccb0b85356",
        format2Revised = "abfb583357749c91b3c14e637818c7bf20ba6df125569a160400616142d6ce5f",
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
        variables += "lease_ms" to SavedValues.of(vLeaseMs)
        variables += "rearmed" to SavedValues.of(vRearmed)
        variables += "expired_at" to SavedValues.of(vExpiredAt)
        variables += "before" to SavedValues.of(vBefore)
        variables += "after" to SavedValues.of(vAfter)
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
        vLeaseMs = SavedValues.uint64(savedGrown.variable("lease_ms"), "lease_ms")
        vRearmed = SavedValues.uint32(savedGrown.variable("rearmed"), "rearmed")
        vExpiredAt = SavedValues.uint64(savedGrown.variable("expired_at"), "expired_at")
        vBefore = SavedValues.uint64(savedGrown.variable("before"), "before")
        vAfter = SavedValues.uint64(savedGrown.variable("after"), "after")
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
        SavedValues.uint64(savedGrown.variable("lease_ms"), "lease_ms")
        SavedValues.uint32(savedGrown.variable("rearmed"), "rearmed")
        SavedValues.uint64(savedGrown.variable("expired_at"), "expired_at")
        SavedValues.uint64(savedGrown.variable("before"), "before")
        SavedValues.uint64(savedGrown.variable("after"), "after")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticLeaseState = StaticLeaseState.Open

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

    // W3C SCXML 3.7: Check if state is a <final> element
    override fun isFinalState(state: StaticLeaseState): Boolean = when (state) {
        is StaticLeaseState.Closed -> true
        else -> false
    }


    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StaticLeaseState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticLeaseState, HistoryId>> =
            listOf(StateTarget(StaticLeaseState.Open))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: open's transition 0, as the microstep reads it.
        val transitionOpenAt0 = EnabledTransition<StaticLeaseState, HistoryId>(
            StaticLeaseState.Open,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: open's transition 1, as the microstep reads it.
        val transitionOpenAt1 = EnabledTransition<StaticLeaseState, HistoryId>(
            StaticLeaseState.Open,
            listOf(StateTarget(StaticLeaseState.Closed)),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: open's transition 2, as the microstep reads it.
        val transitionOpenAt2 = EnabledTransition<StaticLeaseState, HistoryId>(
            StaticLeaseState.Open,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticLeaseState? = when (stateId) {
        "closed" -> StaticLeaseState.Closed
        "open" -> StaticLeaseState.Open
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticLeaseState): String = when (state) {
        is StaticLeaseState.Closed -> "closed"
        is StaticLeaseState.Open -> "open"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticLeaseState): Int = when (state) {
        is StaticLeaseState.Closed -> 1
        is StaticLeaseState.Open -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticLeaseEvent? = when (name) {
        "error.execution" -> StaticLeaseEvent.Error.Execution
        "lease.check" -> StaticLeaseEvent.Lease.Check
        "probe" -> StaticLeaseEvent.Probe
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticLeaseEvent): String? = when (event) {
        is StaticLeaseEvent.Error.Execution -> "error.execution"
        is StaticLeaseEvent.Lease.Check -> "lease.check"
        is StaticLeaseEvent.Probe -> "probe"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticLeaseState, event: StaticLeaseEvent?): EnabledTransition<StaticLeaseState, HistoryId>? = when (state) {
        is StaticLeaseState.Open -> firstEnabledTransitionOfOpen(state, event)
        else -> null
    }


    // open's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfOpen(state: StaticLeaseState, event: StaticLeaseEvent?): EnabledTransition<StaticLeaseState, HistoryId>? = when {
        event is StaticLeaseEvent.Lease.Check && (try { sceNowMs < com.sce.forge.runtime.SceChecked.add(sceInputs.vHeardMs, vLeaseMs) } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticLeaseEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<transition cond='_x.now_ms < heard_ms + lease_ms'>: an integer operation overflowed or failed"); false }) -> TransitionsPart0.transitionOpenAt0
        event is StaticLeaseEvent.Lease.Check -> TransitionsPart0.transitionOpenAt1
        event is StaticLeaseEvent.Probe -> TransitionsPart0.transitionOpenAt2
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_lease.scxml:26 :: _machine
    override fun onEntry(state: StaticLeaseState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticLeaseState.Closed -> onEntryOfClosed()
            is StaticLeaseState.Open -> onEntryOfOpen()
        }
    }


    private fun onEntryOfClosed() {
                // SCE-MAP: static_lease.scxml:53 :: closed :: _state_body
                // W3C SCXML 3.7: Top-level final state reached
                markFinalStateReached()
    }

    private fun onEntryOfOpen() {
                // SCE-MAP: static_lease.scxml:36 :: open :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            // The delay is a string computed from the machine's fields now, and
            // read as the CSS2 time it must be (ARCHITECTURE.md, "Durations"):
            // an operation that fails, or a value that is no time, is the
            // argument error, and the message is not scheduled under some
            // default wait.
            val sendDelayText: String = try {
                com.sce.forge.runtime.SceChecked.sub(com.sce.forge.runtime.SceChecked.add(sceInputs.vHeardMs, vLeaseMs), sceNowMs).toString() + "ms"
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                raisePlatformError(StaticLeaseEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> delayexpr could not be evaluated", "lease")
                return@send true
            }
            val sendDelayUs = com.sce.runtime.SendHelper.parseDelayUs(sendDelayText) ?: run {
                raisePlatformError(StaticLeaseEvent.Error.Execution, ErrorReason.SEND_DELAY_INVALID, "<send> delayexpr is not a CSS2 time", "lease")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("lease", com.sce.runtime.SendHelper.delayTicksMs(sendDelayUs), StaticLeaseEvent.Lease.Check, EventMetadata.sentBy(sessionId, sendId = "lease", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_lease.scxml:26 :: _machine
    override fun onExit(state: StaticLeaseState) {
        when (state) {
            is StaticLeaseState.Closed -> onExitOfClosed()
            is StaticLeaseState.Open -> onExitOfOpen()
        }
    }


    private fun onExitOfClosed() {
                // SCE-MAP: static_lease.scxml:53 :: closed :: _state_body
    }

    private fun onExitOfOpen() {
                // SCE-MAP: static_lease.scxml:36 :: open :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_lease.scxml:26 :: _machine
    override fun executeTransitionContent(source: StaticLeaseState, transitionIndex: Int) {
        when (source) {
            is StaticLeaseState.Open -> transitionContentOfOpen(transitionIndex)
            else -> {}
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
            else -> {}
        }
    }


    private fun transitionContentOfOpenAt0() {
                // SCE-MAP: static_lease.scxml:40 :: open :: _transition_0

            if (try { vRearmed = com.sce.forge.runtime.SceChecked.add(vRearmed, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticLeaseEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='rearmed'>: an integer operation overflowed or failed"); true }) {
                return
            }


            if (run send@{
            // The delay is a string computed from the machine's fields now, and
            // read as the CSS2 time it must be (ARCHITECTURE.md, "Durations"):
            // an operation that fails, or a value that is no time, is the
            // argument error, and the message is not scheduled under some
            // default wait.
            val sendDelayText: String = try {
                com.sce.forge.runtime.SceChecked.sub(com.sce.forge.runtime.SceChecked.add(sceInputs.vHeardMs, vLeaseMs), sceNowMs).toString() + "ms"
            } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                raisePlatformError(StaticLeaseEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<send> delayexpr could not be evaluated", "lease")
                return@send true
            }
            val sendDelayUs = com.sce.runtime.SendHelper.parseDelayUs(sendDelayText) ?: run {
                raisePlatformError(StaticLeaseEvent.Error.Execution, ErrorReason.SEND_DELAY_INVALID, "<send> delayexpr is not a CSS2 time", "lease")
                return@send true
            }
            val sendData = ""
            // W3C SCXML 6.2: Delayed send
            scheduleSend("lease", com.sce.runtime.SendHelper.delayTicksMs(sendDelayUs), StaticLeaseEvent.Lease.Check, EventMetadata.sentBy(sessionId, sendId = "lease", data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
    }

    private fun transitionContentOfOpenAt1() {
                // SCE-MAP: static_lease.scxml:44 :: open :: _transition_1

            vExpiredAt = sceNowMs
    }

    private fun transitionContentOfOpenAt2() {
                // SCE-MAP: static_lease.scxml:47 :: open :: _transition_2

            vBefore = sceInputs.vHeardMs

            // W3C SCXML G.7: <sce:action name="hear">
            actions.hear()

            vAfter = sceInputs.vHeardMs
    }
}
