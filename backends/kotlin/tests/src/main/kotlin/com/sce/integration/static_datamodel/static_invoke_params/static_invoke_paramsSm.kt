// SCE-GENERATED — DO NOT EDIT
// source-hash: baf01b62fcd2057b71b69fd2d8cabefb0ae2fd4e6c2768d557efd6a5dd176f99
// source: static_invoke_params.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_invoke_params.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_invoke_params.scxml:33 :: _machine

package com.sce.integration.static_datamodel.static_invoke_params

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticInvokeParamsState : State {
    data object Plain : StaticInvokeParamsState
    data object Working : StaticInvokeParamsState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticInvokeParamsEvent : Event {
    data object Bump : StaticInvokeParamsEvent
    sealed interface Done : StaticInvokeParamsEvent {
        sealed interface Invoke : Done {
            data object Self : Invoke
            data object Control : Invoke
            data object Watcher : Invoke
            data object Worker : Invoke
        }
    }
    sealed interface Error : StaticInvokeParamsEvent {
        data object Execution : Error
    }
}
// --- State Machine (W3C SCXML) ---

class StaticInvokeParamsStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticInvokeParamsState, StaticInvokeParamsEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `base` datamodel variable, the machine's own. */
    private var vBase: UInt = 4.toUInt()
    /** W3C SCXML 5.2: the `enabled` datamodel variable, the machine's own. */
    private var vEnabled: Boolean = true
    /** W3C SCXML 5.2: the `completed` datamodel variable, published (`sce:direction="out"`). */
    private var vCompleted: UInt = 0.toUInt()

    /** What the published `completed` holds. */
    val completed: UInt get() = vCompleted

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var base: UInt? = null
        var enabled: Boolean? = null
        var completed: UInt? = null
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
        vBase = params.base ?: (4.toUInt())
        vEnabled = params.enabled ?: (true)
        vCompleted = params.completed ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val completed: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticInvokeParamsState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        completed = vCompleted,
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
        first = "f9ab3ba81430cdbce450cf0b6fad5b6cee7263ce0ffd9390d2bba6fd2bba3847",
        revised = "7e605508ff2f4284ef9bb702b856d86b91d58fa56e933f10a11e727f9553c9c2",
        format2First = "f9ab3ba81430cdbce450cf0b6fad5b6cee7263ce0ffd9390d2bba6fd2bba3847",
        format2Revised = "7e605508ff2f4284ef9bb702b856d86b91d58fa56e933f10a11e727f9553c9c2",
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
        variables += "base" to SavedValues.of(vBase)
        variables += "enabled" to SavedValues.of(vEnabled)
        variables += "completed" to SavedValues.of(vCompleted)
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
        vBase = SavedValues.uint32(savedGrown.variable("base"), "base")
        vEnabled = SavedValues.bool(savedGrown.variable("enabled"), "enabled")
        vCompleted = SavedValues.uint32(savedGrown.variable("completed"), "completed")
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
        SavedValues.uint32(savedGrown.variable("base"), "base")
        SavedValues.bool(savedGrown.variable("enabled"), "enabled")
        SavedValues.uint32(savedGrown.variable("completed"), "completed")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // §scxml-6.4: a saved state names the `<invoke>`s whose child is running,
    // and a restore starts each again from its beginning. This document saves
    // only when every invoke is a static child session, a hybrid one among
    // declared candidates, or one a declared host invoker serves.
    override val staticInvokes: List<Pair<String, StaticInvokeParamsState>> = listOf(
        "worker" to StaticInvokeParamsState.Working,
        "control" to StaticInvokeParamsState.Plain,
        "watcher" to StaticInvokeParamsState.Plain,
    )

    override fun restartInvoke(invokeId: String, state: StaticInvokeParamsState) = deferStaticInvoke(invokeId, state)

    override val initialState: StaticInvokeParamsState = StaticInvokeParamsState.Working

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
    override val documentInitialTargets: List<EntryTarget<StaticInvokeParamsState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticInvokeParamsState, HistoryId>> =
            listOf(StateTarget(StaticInvokeParamsState.Working))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: plain's transition 0, as the microstep reads it.
        val transitionPlainAt0 = EnabledTransition<StaticInvokeParamsState, HistoryId>(
            StaticInvokeParamsState.Plain,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: plain's transition 1, as the microstep reads it.
        val transitionPlainAt1 = EnabledTransition<StaticInvokeParamsState, HistoryId>(
            StaticInvokeParamsState.Plain,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: plain's transition 2, as the microstep reads it.
        val transitionPlainAt2 = EnabledTransition<StaticInvokeParamsState, HistoryId>(
            StaticInvokeParamsState.Plain,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: working's transition 0, as the microstep reads it.
        val transitionWorkingAt0 = EnabledTransition<StaticInvokeParamsState, HistoryId>(
            StaticInvokeParamsState.Working,
            listOf(StateTarget(StaticInvokeParamsState.Plain)),
            0,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticInvokeParamsState? = when (stateId) {
        "plain" -> StaticInvokeParamsState.Plain
        "working" -> StaticInvokeParamsState.Working
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticInvokeParamsState): String = when (state) {
        is StaticInvokeParamsState.Plain -> "plain"
        is StaticInvokeParamsState.Working -> "working"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticInvokeParamsState): Int = when (state) {
        is StaticInvokeParamsState.Plain -> 1
        is StaticInvokeParamsState.Working -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticInvokeParamsEvent? = when (name) {
        "bump" -> StaticInvokeParamsEvent.Bump
        "done.invoke" -> StaticInvokeParamsEvent.Done.Invoke.Self
        "done.invoke.control" -> StaticInvokeParamsEvent.Done.Invoke.Control
        "done.invoke.watcher" -> StaticInvokeParamsEvent.Done.Invoke.Watcher
        "done.invoke.worker" -> StaticInvokeParamsEvent.Done.Invoke.Worker
        "error.execution" -> StaticInvokeParamsEvent.Error.Execution
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticInvokeParamsEvent): String? = when (event) {
        is StaticInvokeParamsEvent.Bump -> "bump"
        is StaticInvokeParamsEvent.Done.Invoke.Self -> "done.invoke"
        is StaticInvokeParamsEvent.Done.Invoke.Control -> "done.invoke.control"
        is StaticInvokeParamsEvent.Done.Invoke.Watcher -> "done.invoke.watcher"
        is StaticInvokeParamsEvent.Done.Invoke.Worker -> "done.invoke.worker"
        is StaticInvokeParamsEvent.Error.Execution -> "error.execution"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticInvokeParamsState, event: StaticInvokeParamsEvent?): EnabledTransition<StaticInvokeParamsState, HistoryId>? = when (state) {
        is StaticInvokeParamsState.Plain -> firstEnabledTransitionOfPlain(state, event)
        is StaticInvokeParamsState.Working -> firstEnabledTransitionOfWorking(state, event)
    }


    // plain's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfPlain(state: StaticInvokeParamsState, event: StaticInvokeParamsEvent?): EnabledTransition<StaticInvokeParamsState, HistoryId>? = when {
        event is StaticInvokeParamsEvent.Done.Invoke.Control -> TransitionsPart0.transitionPlainAt0
        event is StaticInvokeParamsEvent.Bump -> TransitionsPart0.transitionPlainAt1
        event is StaticInvokeParamsEvent.Done.Invoke.Watcher -> TransitionsPart0.transitionPlainAt2
        else -> null
    }


    // working's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWorking(state: StaticInvokeParamsState, event: StaticInvokeParamsEvent?): EnabledTransition<StaticInvokeParamsState, HistoryId>? = when {
        event is StaticInvokeParamsEvent.Done.Invoke.Worker -> TransitionsPart0.transitionWorkingAt0
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_invoke_params.scxml:33 :: _machine
    override fun onEntry(state: StaticInvokeParamsState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticInvokeParamsState.Plain -> onEntryOfPlain()
            is StaticInvokeParamsState.Working -> onEntryOfWorking()
        }
    }


    private fun onEntryOfPlain() {
                // SCE-MAP: static_invoke_params.scxml:64 :: plain :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("control", StaticInvokeParamsState.Plain)
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("watcher", StaticInvokeParamsState.Plain)
    }

    private fun onEntryOfWorking() {
                // SCE-MAP: static_invoke_params.scxml:40 :: working :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            if (try { vBase = com.sce.forge.runtime.SceChecked.add(vBase, 3.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='base'>: an integer operation overflowed or failed"); true }) {
                return@run
            }
                }
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("worker", StaticInvokeParamsState.Working)
    }

    // W3C SCXML 6.4: defer the start of the child session of the
    // `<invoke type="scxml">` (a static child, or a hybrid one that names its
    // child by `srcexpr`) `invokeId`, held by `state`, to the macrostep's
    // end. One body for the two things that start a child: entering the state
    // (`onEntry` above) and a restore, which starts again each running
    // invocation a saved state lists (`restartInvoke`). The child is not saved,
    // so what a restore needs is exactly what entering the state does, and two
    // spellings of it would be two places a change to one is forgotten in the
    // other. A state that exits before the macrostep ends cancels the entry
    // (`cancelPendingInvokesForState`) in either case.
    //
    // Each invoke's start is a method of its own (`startInvokeOf<State>At<n>`,
    // `n` its place among its state's invokes), and this dispatches to it with
    // one call an arm, for the reason `onEntry` does.
    private fun deferStaticInvoke(invokeId: String, state: StaticInvokeParamsState) {
        when (invokeId) {
            "control" -> startInvokeOfPlainAt0(state)
            "watcher" -> startInvokeOfPlainAt1(state)
            "worker" -> startInvokeOfWorkingAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfPlainAt0(state: StaticInvokeParamsState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "plain.${nextInvokeStart("control")}.control"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticInvokeParamsSceSynthInvokeControlStateMachine(), generatedInvokeId)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("control", childSM, false, StaticInvokeParamsEvent.Done.Invoke.Control, "", generatedInvokeId, "", "static_invoke_params__sce_synth_invoke__control", "control")
                }
            }
    }

    private fun startInvokeOfPlainAt1(state: StaticInvokeParamsState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "plain.${nextInvokeStart("watcher")}.watcher"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticInvokeParamsSceSynthInvokeWatcherStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = StaticInvokeParamsSceSynthInvokeWatcherStateMachine.InvokeParams()
                    childSeed.start = vBase
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("watcher", childSM, false, StaticInvokeParamsEvent.Done.Invoke.Watcher, "", generatedInvokeId, "", "static_invoke_params__sce_synth_invoke__watcher", "watcher")
                }
            }
    }

    private fun startInvokeOfWorkingAt0(state: StaticInvokeParamsState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "working.${nextInvokeStart("worker")}.worker"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticInvokeParamsSceSynthInvokeWorkerStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = StaticInvokeParamsSceSynthInvokeWorkerStateMachine.InvokeParams()
                    childSeed.start = vBase
                    childSeed.enabled = vEnabled
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("worker", childSM, false, StaticInvokeParamsEvent.Done.Invoke.Worker, "", generatedInvokeId, "", "static_invoke_params__sce_synth_invoke__worker", "worker")
                }
            }
    }

    // docs/adr/0045, section 3, steps 1 and 3: the machine of a running child a
    // saved state lists, built as the `<invoke>` that started it builds it and
    // with what a start does with the child once built. Nothing is evaluated here:
    // no `<param>`, no `srcexpr`, no `idlocation` — the child resumes where it
    // stood, and a hybrid child is the candidate its saved `document` names,
    // whatever the `srcexpr` reads now.
    //
    // Each invoke's child is built by a method of its own
    // (`savedChildOf<State>At<n>`), and this dispatches to it with one
    // call an arm, for the reason `onEntry` does.
    override fun buildSavedChild(child: SavedChild): ResumedChild<StaticInvokeParamsEvent> = when (child.id) {
        "control" -> savedChildOfPlainAt0(child)
        "watcher" -> savedChildOfPlainAt1(child)
        "worker" -> savedChildOfWorkingAt0(child)
        else -> throw StateRefusal("the document has no child session '${child.id}'")
    }


    private fun savedChildOfPlainAt0(child: SavedChild): ResumedChild<StaticInvokeParamsEvent> =
        if (child.document == "static_invoke_params__sce_synth_invoke__control") {
            ResumedChild(
                StaticInvokeParamsSceSynthInvokeControlStateMachine(),
                false, StaticInvokeParamsEvent.Done.Invoke.Control, "", "", "control",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    private fun savedChildOfPlainAt1(child: SavedChild): ResumedChild<StaticInvokeParamsEvent> =
        if (child.document == "static_invoke_params__sce_synth_invoke__watcher") {
            ResumedChild(
                StaticInvokeParamsSceSynthInvokeWatcherStateMachine(),
                false, StaticInvokeParamsEvent.Done.Invoke.Watcher, "", "", "watcher",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    private fun savedChildOfWorkingAt0(child: SavedChild): ResumedChild<StaticInvokeParamsEvent> =
        if (child.document == "static_invoke_params__sce_synth_invoke__worker") {
            ResumedChild(
                StaticInvokeParamsSceSynthInvokeWorkerStateMachine(),
                false, StaticInvokeParamsEvent.Done.Invoke.Worker, "", "", "worker",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_invoke_params.scxml:33 :: _machine
    override fun onExit(state: StaticInvokeParamsState) {
        when (state) {
            is StaticInvokeParamsState.Plain -> onExitOfPlain()
            is StaticInvokeParamsState.Working -> onExitOfWorking()
        }
    }


    private fun onExitOfPlain() {
                // SCE-MAP: static_invoke_params.scxml:64 :: plain :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StaticInvokeParamsState.Plain)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("control")
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("watcher")
    }

    private fun onExitOfWorking() {
                // SCE-MAP: static_invoke_params.scxml:40 :: working :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StaticInvokeParamsState.Working)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("worker")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_invoke_params.scxml:33 :: _machine
    override fun executeTransitionContent(source: StaticInvokeParamsState, transitionIndex: Int) {
        when (source) {
            is StaticInvokeParamsState.Plain -> transitionContentOfPlain(transitionIndex)
            is StaticInvokeParamsState.Working -> transitionContentOfWorking(transitionIndex)
        }
    }


    // The content of `plain`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfPlain(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfPlainAt0()
            1 -> transitionContentOfPlainAt1()
            2 -> transitionContentOfPlainAt2()
            else -> {}
        }
    }


    private fun transitionContentOfPlainAt0() {
                // SCE-MAP: static_invoke_params.scxml:80 :: plain :: _transition_0

            if (try { vCompleted = com.sce.forge.runtime.SceChecked.add(vCompleted, 100.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='completed'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfPlainAt1() {
                // SCE-MAP: static_invoke_params.scxml:98 :: plain :: _transition_1

            if (try { vBase = com.sce.forge.runtime.SceChecked.add(vBase, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='base'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfPlainAt2() {
                // SCE-MAP: static_invoke_params.scxml:101 :: plain :: _transition_2

            if (try { vCompleted = com.sce.forge.runtime.SceChecked.add(vCompleted, 10.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='completed'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    // The content of `working`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfWorking(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfWorkingAt0()
            else -> {}
        }
    }


    private fun transitionContentOfWorkingAt0() {
                // SCE-MAP: static_invoke_params.scxml:60 :: working :: _transition_0

            if (try { vCompleted = com.sce.forge.runtime.SceChecked.add(vCompleted, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeParamsEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='completed'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
